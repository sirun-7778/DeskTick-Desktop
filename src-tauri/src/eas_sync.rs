//! Minimal Exchange ActiveSync (EAS) read-only calendar client.
//!
//! WeCom's current "同步至其他日历" page hands out an Exchange account
//! (`server`, username, generated password) rather than a CalDAV URL. This
//! module implements just enough of MS-ASCMD / MS-ASWBXML to read a calendar:
//! Provision (device policy) → FolderSync (find calendar folders) → Sync
//! (read calendar items). It converts the returned items to a synthetic iCalendar
//! document and feeds them through the existing parser (RRULE expansion,
//! today's-window filtering and status handling).

use chrono::{DateTime, Datelike, Local, NaiveDateTime, TimeZone, Utc, Weekday};
use reqwest::Client;

use crate::calendar_sync::{parse_ics_between, ScheduleItem};
use crate::config::CalendarSource;

const PROTOCOL_VERSION: &str = "14.0";
const MAX_EAS_BODY_BYTES: usize = 10 * 1024 * 1024;
const MAX_SYNC_PAGES: usize = 30;
const WINDOW_SIZE: &str = "100";

const PAGE_AIRSYNC: u8 = 0;
const PAGE_CALENDAR: u8 = 4;
const PAGE_FOLDER: u8 = 7;
const PAGE_PROVISION: u8 = 14;
const PAGE_SETTINGS: u8 = 18;

const AIRSYNC_SYNC: u8 = 0x05;
const AIRSYNC_ADD: u8 = 0x07;
const AIRSYNC_CHANGE: u8 = 0x08;
const AIRSYNC_SYNC_KEY: u8 = 0x0B;
const AIRSYNC_SERVER_ID: u8 = 0x0D;
const AIRSYNC_STATUS: u8 = 0x0E;
const AIRSYNC_COLLECTION: u8 = 0x0F;
const AIRSYNC_COLLECTION_ID: u8 = 0x12;
const AIRSYNC_MORE_AVAILABLE: u8 = 0x14;
const AIRSYNC_WINDOW_SIZE: u8 = 0x15;
const AIRSYNC_COLLECTIONS: u8 = 0x1C;
const AIRSYNC_APPLICATION_DATA: u8 = 0x1D;

const FOLDER_SERVER_ID: u8 = 0x08;
const FOLDER_TYPE: u8 = 0x0A;
const FOLDER_STATUS: u8 = 0x0C;
const FOLDER_ADD: u8 = 0x0F;
const FOLDER_SYNC_KEY: u8 = 0x12;
const FOLDER_SYNC: u8 = 0x16;

const PROVISION: u8 = 0x05;
const PROVISION_POLICIES: u8 = 0x06;
const PROVISION_POLICY: u8 = 0x07;
const PROVISION_POLICY_TYPE: u8 = 0x08;
const PROVISION_POLICY_KEY: u8 = 0x09;
const PROVISION_STATUS: u8 = 0x0B;

const SETTINGS_SET: u8 = 0x08;
const SETTINGS_DEVICE_INFORMATION: u8 = 0x16;
const SETTINGS_MODEL: u8 = 0x17;
const SETTINGS_FRIENDLY_NAME: u8 = 0x19;
const SETTINGS_OS: u8 = 0x1A;
const SETTINGS_USER_AGENT: u8 = 0x20;

const CALENDAR_ALL_DAY_EVENT: u8 = 0x06;
const CALENDAR_END_TIME: u8 = 0x12;
const CALENDAR_LOCATION: u8 = 0x17;
const CALENDAR_RECURRENCE: u8 = 0x1B;
const CALENDAR_RECURRENCE_TYPE: u8 = 0x1C;
const CALENDAR_RECURRENCE_UNTIL: u8 = 0x1D;
const CALENDAR_RECURRENCE_OCCURRENCES: u8 = 0x1E;
const CALENDAR_RECURRENCE_INTERVAL: u8 = 0x1F;
const CALENDAR_RECURRENCE_DAY_OF_WEEK: u8 = 0x20;
const CALENDAR_RECURRENCE_DAY_OF_MONTH: u8 = 0x21;
const CALENDAR_RECURRENCE_WEEK_OF_MONTH: u8 = 0x22;
const CALENDAR_RECURRENCE_MONTH_OF_YEAR: u8 = 0x23;
const CALENDAR_SUBJECT: u8 = 0x26;
const CALENDAR_START_TIME: u8 = 0x27;
const CALENDAR_UID: u8 = 0x28;

#[derive(Debug, Clone, Default)]
struct WbNode {
    page: u8,
    token: u8,
    text: String,
    children: Vec<WbNode>,
}

struct WbWriter {
    body: Vec<u8>,
    page: u8,
}

impl WbWriter {
    fn new() -> Self {
        Self {
            body: Vec::new(),
            page: 0,
        }
    }

    fn switch_page(&mut self, page: u8) {
        if self.page != page {
            self.body.push(0x00);
            self.body.push(page);
            self.page = page;
        }
    }

    fn open(&mut self, page: u8, token: u8) -> &mut Self {
        self.switch_page(page);
        self.body.push(token | 0x40);
        self
    }

    fn close(&mut self) -> &mut Self {
        self.body.push(0x01);
        self
    }

    fn text(&mut self, text: &str) -> &mut Self {
        self.body.push(0x03);
        self.body.extend_from_slice(text.as_bytes());
        self.body.push(0x00);
        self
    }

    fn leaf(&mut self, page: u8, token: u8, text: &str) -> &mut Self {
        self.open(page, token).text(text).close()
    }

    fn render(self) -> Vec<u8> {
        // WBXML 1.3, public id 1, UTF-8, empty string table.
        let mut out = Vec::with_capacity(self.body.len() + 4);
        out.extend_from_slice(&[0x03, 0x01, 0x6A, 0x00]);
        out.extend_from_slice(&self.body);
        out
    }
}

struct WbReader<'a> {
    data: &'a [u8],
    pos: usize,
    page: u8,
}

impl<'a> WbReader<'a> {
    fn read_mb_uint(&self, mut pos: usize) -> Result<(u32, usize), String> {
        let mut value = 0u32;
        let mut count = 0;
        loop {
            if pos >= self.data.len() {
                return Err("Exchange 数据不完整".into());
            }
            let byte = self.data[pos];
            pos += 1;
            count += 1;
            if count > 5 {
                return Err("Exchange 数据格式异常".into());
            }
            value = (value << 7) | u32::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                break;
            }
        }
        Ok((value, pos))
    }

    fn read_into(&mut self, parent: &mut WbNode) -> Result<(), String> {
        loop {
            if self.pos >= self.data.len() {
                return Ok(());
            }
            let byte = self.data[self.pos];
            self.pos += 1;
            match byte {
                0x01 => return Ok(()),
                0x00 => {
                    if self.pos >= self.data.len() {
                        return Err("Exchange 数据格式异常".into());
                    }
                    self.page = self.data[self.pos];
                    self.pos += 1;
                }
                0x03 => {
                    let start = self.pos;
                    while self.pos < self.data.len() && self.data[self.pos] != 0 {
                        self.pos += 1;
                    }
                    if self.pos >= self.data.len() {
                        return Err("Exchange 文本数据不完整".into());
                    }
                    let text = std::str::from_utf8(&self.data[start..self.pos])
                        .map_err(|_| "Exchange 文本不是 UTF-8".to_string())?;
                    parent.text.push_str(text);
                    self.pos += 1;
                }
                0xC3 => {
                    let (length, next) = self.read_mb_uint(self.pos)?;
                    self.pos = next
                        .checked_add(length as usize)
                        .filter(|end| *end <= self.data.len())
                        .ok_or_else(|| "Exchange 二进制数据不完整".to_string())?;
                }
                0x04 | 0x02 => return Err("Exchange 响应使用了不支持的 WBXML 编码".into()),
                _ => {
                    let page = self.page;
                    let token = byte & 0x3F;
                    let has_content = byte & 0x40 != 0;
                    let mut node = WbNode {
                        page,
                        token,
                        text: String::new(),
                        children: Vec::new(),
                    };
                    if has_content {
                        self.read_into(&mut node)?;
                    }
                    parent.children.push(node);
                }
            }
        }
    }
}

fn parse_wbxml(data: &[u8]) -> Result<Vec<WbNode>, String> {
    if data.len() < 4 {
        return Err("Exchange 响应为空或格式异常".into());
    }
    let mut reader = WbReader {
        data,
        pos: 3,
        page: 0,
    };
    let (string_table_length, after_length) = reader.read_mb_uint(reader.pos)?;
    let body_start = after_length
        .checked_add(string_table_length as usize)
        .filter(|start| *start <= data.len())
        .ok_or_else(|| "Exchange 响应格式异常".to_string())?;
    reader.pos = body_start;
    let mut root = WbNode::default();
    reader.read_into(&mut root)?;
    Ok(root.children)
}

fn find_in_node<'a>(node: &'a WbNode, page: u8, token: u8) -> Option<&'a WbNode> {
    if node.page == page && node.token == token {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_in_node(child, page, token) {
            return Some(found);
        }
    }
    None
}

fn find_in_nodes<'a>(nodes: &'a [WbNode], page: u8, token: u8) -> Option<&'a WbNode> {
    nodes.iter().find_map(|node| find_in_node(node, page, token))
}

fn collect_nodes<'a>(node: &'a WbNode, page: u8, token: u8, out: &mut Vec<&'a WbNode>) {
    if node.page == page && node.token == token {
        out.push(node);
    }
    for child in &node.children {
        collect_nodes(child, page, token, out);
    }
}

fn nodes_of<'a>(nodes: &'a [WbNode], page: u8, token: u8) -> Vec<&'a WbNode> {
    let mut out = Vec::new();
    for node in nodes {
        collect_nodes(node, page, token, &mut out);
    }
    out
}

fn node_text(node: &WbNode) -> &str {
    node.text.trim()
}

fn field_text(node: &WbNode, page: u8, token: u8) -> Option<String> {
    find_in_node(node, page, token)
        .map(node_text)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn provision_device_request() -> Vec<u8> {
    let mut writer = WbWriter::new();
    writer
        .open(PAGE_PROVISION, PROVISION)
        .open(PAGE_SETTINGS, SETTINGS_DEVICE_INFORMATION)
        .open(PAGE_SETTINGS, SETTINGS_SET)
        .leaf(PAGE_SETTINGS, SETTINGS_MODEL, "DeskTick")
        .leaf(PAGE_SETTINGS, SETTINGS_FRIENDLY_NAME, "DeskTick Desktop")
        .leaf(PAGE_SETTINGS, SETTINGS_OS, std::env::consts::OS)
        .leaf(
            PAGE_SETTINGS,
            SETTINGS_USER_AGENT,
            concat!("DeskTick/", env!("CARGO_PKG_VERSION")),
        )
        .close()
        .close()
        .open(PAGE_PROVISION, PROVISION_POLICIES)
        .open(PAGE_PROVISION, PROVISION_POLICY)
        .leaf(
            PAGE_PROVISION,
            PROVISION_POLICY_TYPE,
            "MS-EAS-Provisioning-WBXML",
        )
        .close()
        .close()
        .close();
    writer.render()
}

fn provision_ack_request(policy_key: &str) -> Vec<u8> {
    let mut writer = WbWriter::new();
    writer
        .open(PAGE_PROVISION, PROVISION)
        .open(PAGE_PROVISION, PROVISION_POLICIES)
        .open(PAGE_PROVISION, PROVISION_POLICY)
        .leaf(
            PAGE_PROVISION,
            PROVISION_POLICY_TYPE,
            "MS-EAS-Provisioning-WBXML",
        )
        .leaf(PAGE_PROVISION, PROVISION_POLICY_KEY, policy_key)
        .leaf(PAGE_PROVISION, PROVISION_STATUS, "1")
        .close()
        .close()
        .close();
    writer.render()
}

fn folder_sync_request() -> Vec<u8> {
    let mut writer = WbWriter::new();
    writer
        .open(PAGE_FOLDER, FOLDER_SYNC)
        .leaf(PAGE_FOLDER, FOLDER_SYNC_KEY, "0")
        .close();
    writer.render()
}

fn sync_request(sync_key: &str, collection_id: &str) -> Vec<u8> {
    let mut writer = WbWriter::new();
    writer
        .open(PAGE_AIRSYNC, AIRSYNC_SYNC)
        .open(PAGE_AIRSYNC, AIRSYNC_COLLECTIONS)
        .open(PAGE_AIRSYNC, AIRSYNC_COLLECTION)
        .leaf(PAGE_AIRSYNC, AIRSYNC_SYNC_KEY, sync_key)
        .leaf(PAGE_AIRSYNC, AIRSYNC_COLLECTION_ID, collection_id)
        .leaf(PAGE_AIRSYNC, AIRSYNC_WINDOW_SIZE, WINDOW_SIZE)
        .close()
        .close()
        .close();
    writer.render()
}

fn active_sync_endpoint(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("请填写 Exchange 服务器地址".into());
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let mut url = reqwest::Url::parse(&with_scheme)
        .map_err(|error| format!("Exchange 服务器地址无效：{error}"))?;
    if !url
        .path()
        .trim_end_matches('/')
        .to_ascii_lowercase()
        .ends_with("microsoft-server-activesync")
    {
        url.set_path("/Microsoft-Server-ActiveSync");
    }
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.to_string())
}

fn eas_http_error(status: u16) -> String {
    match status {
        401 | 403 => format!("Exchange 账号、密码或权限不正确（HTTP {status}）"),
        449 => "Exchange 服务要求设备安全策略，暂时无法完成同步（HTTP 449）".into(),
        503 | 504 => format!("Exchange 服务暂时不可用（HTTP {status}）"),
        _ => format!("Exchange 服务返回 HTTP {status}"),
    }
}

struct EasClient<'a> {
    http: &'a Client,
    endpoint: String,
    username: String,
    password: String,
    device_id: String,
    policy_key: Option<String>,
}

impl<'a> EasClient<'a> {
    fn new(http: &'a Client, source: &CalendarSource) -> Result<Self, String> {
        let username = source.username.clone().unwrap_or_default();
        let password = source.password.clone().unwrap_or_default();
        if username.trim().is_empty() || password.is_empty() {
            return Err("请填写企业微信「同步至其他日历」页面给出的账号和密码".into());
        }
        let compact: String = source
            .id
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .take(16)
            .collect();
        let device_id = if compact.is_empty() {
            "DeskTick-0000000000000000".into()
        } else {
            format!("DeskTick-{compact}")
        };
        Ok(Self {
            http,
            endpoint: active_sync_endpoint(&source.url)?,
            username: username.trim().to_string(),
            password,
            device_id,
            policy_key: None,
        })
    }

    async fn post(
        &self,
        command: &str,
        body: Vec<u8>,
        extra_params: &[(&str, &str)],
    ) -> Result<Vec<u8>, String> {
        let mut params: Vec<(&str, &str)> = vec![
            ("Cmd", command),
            ("User", self.username.as_str()),
            ("DeviceId", self.device_id.as_str()),
            ("DeviceType", "DeskTick"),
        ];
        params.extend_from_slice(extra_params);
        let mut request = self
            .http
            .post(&self.endpoint)
            .query(&params)
            .header("Content-Type", "application/vnd.ms-sync.wbxml")
            .header("MS-ASProtocolVersion", PROTOCOL_VERSION)
            .header("User-Agent", format!("DeskTick/{}", env!("CARGO_PKG_VERSION")))
            .body(body)
            .basic_auth(&self.username, Some(&self.password));
        if let Some(policy_key) = &self.policy_key {
            request = request.header("X-MS-PolicyKey", policy_key);
        }
        let response = request
            .send()
            .await
            .map_err(|error| format!("连接 Exchange 服务失败：{error}"))?;
        if !response.status().is_success() {
            return Err(eas_http_error(response.status().as_u16()));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|error| format!("读取 Exchange 响应失败：{error}"))?;
        if bytes.len() > MAX_EAS_BODY_BYTES {
            return Err("Exchange 响应过大".into());
        }
        Ok(bytes.to_vec())
    }

    async fn provision(&mut self) -> Result<(), String> {
        let response = self
            .post("Provision", provision_device_request(), &[])
            .await?;
        let nodes = parse_wbxml(&response)?;
        if let Some(status) = find_in_nodes(&nodes, PAGE_PROVISION, PROVISION_STATUS)
            .map(node_text)
            .filter(|status| !status.is_empty())
        {
            if status != "1" {
                return Err(format!("Exchange 设备配置失败（status {status}）"));
            }
        }
        let temporary_key = find_in_nodes(&nodes, PAGE_PROVISION, PROVISION_POLICY_KEY)
            .map(node_text)
            .filter(|key| !key.is_empty())
            .ok_or_else(|| "Exchange 设备配置没有返回策略密钥".to_string())?
            .to_string();

        let response = self
            .post(
                "Provision",
                provision_ack_request(&temporary_key),
                &[("PolicyKey", temporary_key.as_str())],
            )
            .await?;
        let nodes = parse_wbxml(&response)?;
        if let Some(status) = find_in_nodes(&nodes, PAGE_PROVISION, PROVISION_STATUS)
            .map(node_text)
            .filter(|status| !status.is_empty())
        {
            if status != "1" {
                return Err(format!("Exchange 设备配置失败（status {status}）"));
            }
        }
        let final_key = find_in_nodes(&nodes, PAGE_PROVISION, PROVISION_POLICY_KEY)
            .map(node_text)
            .filter(|key| !key.is_empty())
            .map(str::to_string)
            .unwrap_or(temporary_key);
        self.policy_key = Some(final_key);
        Ok(())
    }

    async fn list_calendar_folders(&self) -> Result<Vec<String>, String> {
        let response = self
            .post("FolderSync", folder_sync_request(), &[])
            .await?;
        let nodes = parse_wbxml(&response)?;
        if let Some(status) = find_in_nodes(&nodes, PAGE_FOLDER, FOLDER_STATUS)
            .map(node_text)
            .filter(|status| !status.is_empty())
        {
            if status != "1" {
                return Err(format!("Exchange 文件夹同步失败（status {status}）"));
            }
        }
        let mut folders = Vec::new();
        for add in nodes_of(&nodes, PAGE_FOLDER, FOLDER_ADD) {
            let is_calendar = field_text(add, PAGE_FOLDER, FOLDER_TYPE).as_deref() == Some("8");
            if !is_calendar {
                continue;
            }
            if let Some(server_id) = field_text(add, PAGE_FOLDER, FOLDER_SERVER_ID) {
                if !folders.contains(&server_id) {
                    folders.push(server_id);
                }
            }
        }
        if folders.is_empty() {
            return Err("Exchange 账号下没有可读取的日历".into());
        }
        Ok(folders)
    }

    async fn fetch_folder_events(
        &self,
        collection_id: &str,
    ) -> Result<Vec<EasEvent>, String> {
        let mut events = Vec::new();
        let mut sync_key = "0".to_string();
        for _ in 0..MAX_SYNC_PAGES {
            let was_bootstrap = sync_key == "0";
            let response = self
                .post("Sync", sync_request(&sync_key, collection_id), &[])
                .await?;
            let nodes = parse_wbxml(&response)?;
            let sync_node = find_in_nodes(&nodes, PAGE_AIRSYNC, AIRSYNC_SYNC)
                .ok_or_else(|| "Exchange 同步响应格式异常".to_string())?;
            if let Some(status) = find_in_node(sync_node, PAGE_AIRSYNC, AIRSYNC_STATUS)
                .map(node_text)
                .filter(|status| !status.is_empty())
            {
                if status != "1" {
                    return Err(format!("Exchange 日历同步失败（status {status}）"));
                }
            }
            let new_sync_key = find_in_node(sync_node, PAGE_AIRSYNC, AIRSYNC_SYNC_KEY)
                .map(node_text)
                .filter(|key| !key.is_empty())
                .map(str::to_string);
            let more_available = find_in_node(sync_node, PAGE_AIRSYNC, AIRSYNC_MORE_AVAILABLE).is_some();

            for node in nodes_of(&[sync_node.clone()], PAGE_AIRSYNC, AIRSYNC_ADD)
                .into_iter()
                .chain(nodes_of(&[sync_node.clone()], PAGE_AIRSYNC, AIRSYNC_CHANGE))
            {
                let server_id = field_text(node, PAGE_AIRSYNC, AIRSYNC_SERVER_ID).unwrap_or_default();
                let Some(application_data) = find_in_node(node, PAGE_AIRSYNC, AIRSYNC_APPLICATION_DATA) else {
                    continue;
                };
                if let Some(event) = parse_event(application_data, &server_id) {
                    events.push(event);
                }
            }

            let Some(new_sync_key) = new_sync_key else {
                break;
            };
            let same_key = new_sync_key == sync_key;
            sync_key = new_sync_key;
            if !more_available && !was_bootstrap {
                break;
            }
            if same_key && more_available {
                return Err("Exchange 日历同步未能继续（SyncKey 未变化）".into());
            }
        }
        Ok(events)
    }
}

#[derive(Debug, Clone, Default)]
struct EasRecurrence {
    kind: Option<u32>,
    until: Option<String>,
    occurrences: Option<u32>,
    interval: Option<u32>,
    day_of_week: Option<u32>,
    day_of_month: Option<u32>,
    week_of_month: Option<u32>,
    month_of_year: Option<u32>,
}

#[derive(Debug, Clone, Default)]
struct EasEvent {
    uid: String,
    subject: String,
    start: String,
    end: String,
    all_day: bool,
    location: Option<String>,
    recurrence: Option<EasRecurrence>,
}

fn parse_event(application_data: &WbNode, server_id: &str) -> Option<EasEvent> {
    let start = field_text(application_data, PAGE_CALENDAR, CALENDAR_START_TIME)?;
    let end = field_text(application_data, PAGE_CALENDAR, CALENDAR_END_TIME)?;
    if parse_eas_utc(&start).is_none() || parse_eas_utc(&end).is_none() {
        return None;
    }
    let recurrence = find_in_node(application_data, PAGE_CALENDAR, CALENDAR_RECURRENCE).map(
        |node| EasRecurrence {
            kind: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_TYPE)
                .and_then(|value| value.parse().ok()),
            until: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_UNTIL),
            occurrences: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_OCCURRENCES)
                .and_then(|value| value.parse().ok()),
            interval: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_INTERVAL)
                .and_then(|value| value.parse().ok()),
            day_of_week: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_DAY_OF_WEEK)
                .and_then(|value| value.parse().ok()),
            day_of_month: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_DAY_OF_MONTH)
                .and_then(|value| value.parse().ok()),
            week_of_month: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_WEEK_OF_MONTH)
                .and_then(|value| value.parse().ok()),
            month_of_year: field_text(node, PAGE_CALENDAR, CALENDAR_RECURRENCE_MONTH_OF_YEAR)
                .and_then(|value| value.parse().ok()),
        },
    );
    Some(EasEvent {
        uid: field_text(application_data, PAGE_CALENDAR, CALENDAR_UID)
            .unwrap_or_else(|| server_id.to_string()),
        subject: field_text(application_data, PAGE_CALENDAR, CALENDAR_SUBJECT)
            .unwrap_or_else(|| "(无标题)".to_string()),
        start,
        end,
        all_day: field_text(application_data, PAGE_CALENDAR, CALENDAR_ALL_DAY_EVENT).as_deref() == Some("1"),
        location: field_text(application_data, PAGE_CALENDAR, CALENDAR_LOCATION),
        recurrence,
    })
}

fn parse_eas_utc(value: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(value.trim(), "%Y%m%dT%H%M%SZ")
        .ok()
        .map(|naive| Utc.from_utc_datetime(&naive))
}

fn ics_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\r', "")
        .replace('\n', "\\n")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

fn weekday_from_bit(bit: u32) -> Option<Weekday> {
    match bit {
        1 => Some(Weekday::Sun),
        2 => Some(Weekday::Mon),
        4 => Some(Weekday::Tue),
        8 => Some(Weekday::Wed),
        16 => Some(Weekday::Thu),
        32 => Some(Weekday::Fri),
        64 => Some(Weekday::Sat),
        _ => None,
    }
}

fn weekday_code(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "MO",
        Weekday::Tue => "TU",
        Weekday::Wed => "WE",
        Weekday::Thu => "TH",
        Weekday::Fri => "FR",
        Weekday::Sat => "SA",
        Weekday::Sun => "SU",
    }
}

fn weekdays_from_mask(mask: u32) -> Vec<Weekday> {
    [1, 2, 4, 8, 16, 32, 64]
        .into_iter()
        .filter_map(|bit| {
            if mask & bit != 0 {
                weekday_from_bit(bit)
            } else {
                None
            }
        })
        .collect()
}

fn recurrence_to_rrule(recurrence: &EasRecurrence, start: DateTime<Utc>) -> Option<String> {
    let kind = recurrence.kind?;
    let mut parts: Vec<String> = Vec::new();
    match kind {
        0 => parts.push("FREQ=DAILY".into()),
        1 => {
            parts.push("FREQ=WEEKLY".into());
            let weekdays = recurrence
                .day_of_week
                .map(weekdays_from_mask)
                .filter(|days| !days.is_empty())
                .unwrap_or_else(|| vec![start.weekday()]);
            let values: Vec<&str> = weekdays.iter().map(|weekday| weekday_code(*weekday)).collect();
            parts.push(format!("BYDAY={}", values.join(",")));
        }
        2 => {
            parts.push("FREQ=MONTHLY".into());
            let day = recurrence.day_of_month.unwrap_or_else(|| start.day());
            parts.push(format!("BYMONTHDAY={day}"));
        }
        3 => {
            parts.push("FREQ=MONTHLY".into());
            let weekday = weekdays_from_mask(recurrence.day_of_week.unwrap_or(0))
                .into_iter()
                .next()?;
            let week = match recurrence.week_of_month.unwrap_or(1) {
                5 => -1,
                value => i64::from(value),
            };
            parts.push(format!("BYDAY={}{}", week, weekday_code(weekday)));
        }
        4 => {
            parts.push("FREQ=YEARLY".into());
            parts.push(format!(
                "BYMONTH={}",
                recurrence.month_of_year.unwrap_or_else(|| start.month())
            ));
            parts.push(format!(
                "BYMONTHDAY={}",
                recurrence.day_of_month.unwrap_or_else(|| start.day())
            ));
        }
        5 => {
            parts.push("FREQ=YEARLY".into());
            let weekday = weekdays_from_mask(recurrence.day_of_week.unwrap_or(0))
                .into_iter()
                .next()?;
            let week = match recurrence.week_of_month.unwrap_or(1) {
                5 => -1,
                value => i64::from(value),
            };
            parts.push(format!(
                "BYMONTH={}",
                recurrence.month_of_year.unwrap_or_else(|| start.month())
            ));
            parts.push(format!("BYDAY={}{}", week, weekday_code(weekday)));
        }
        _ => return None,
    }
    if let Some(interval) = recurrence.interval.filter(|value| *value > 1) {
        parts.push(format!("INTERVAL={interval}"));
    }
    if let Some(until) = recurrence.until.as_deref().filter(|until| !until.is_empty()) {
        parts.push(format!("UNTIL={until}"));
    } else if let Some(occurrences) = recurrence.occurrences.filter(|occurrences| *occurrences > 0) {
        parts.push(format!("COUNT={occurrences}"));
    }
    Some(parts.join(";"))
}

fn events_to_ics(events: &[EasEvent]) -> String {
    let mut out = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//DeskTick//Exchange ActiveSync//CN\r\n",
    );
    for (index, event) in events.iter().enumerate() {
        let (Some(start), Some(end)) = (parse_eas_utc(&event.start), parse_eas_utc(&event.end))
        else {
            continue;
        };
        let uid = if event.uid.trim().is_empty() {
            format!("eas-{index}")
        } else {
            event.uid.trim().to_string()
        };
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{}\r\n", ics_escape(&uid)));
        out.push_str(&format!("SUMMARY:{}\r\n", ics_escape(&event.subject)));
        if let Some(location) = event.location.as_deref().filter(|value| !value.trim().is_empty()) {
            out.push_str(&format!("LOCATION:{}\r\n", ics_escape(location)));
        }
        if event.all_day {
            let start_date = start.with_timezone(&Local).date_naive();
            let mut end_date = end.with_timezone(&Local).date_naive();
            if end_date <= start_date {
                end_date = start_date.succ_opt().unwrap_or(start_date);
            }
            out.push_str(&format!(
                "DTSTART;VALUE=DATE:{}\r\n",
                start_date.format("%Y%m%d")
            ));
            out.push_str(&format!(
                "DTEND;VALUE=DATE:{}\r\n",
                end_date.format("%Y%m%d")
            ));
        } else {
            out.push_str(&format!("DTSTART:{}\r\n", event.start.trim()));
            out.push_str(&format!("DTEND:{}\r\n", event.end.trim()));
        }
        if let Some(recurrence) = &event.recurrence {
            if let Some(rrule) = recurrence_to_rrule(recurrence, start) {
                out.push_str(&format!("RRULE:{rrule}\r\n"));
            }
        }
        out.push_str("END:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Read one EAS source (all of the account's calendar folders) and return
/// events intersecting the requested local-day window.
pub async fn fetch_events(
    client: &Client,
    source: &CalendarSource,
    day_start: DateTime<Local>,
    day_end: DateTime<Local>,
    now: DateTime<Local>,
) -> Result<Vec<ScheduleItem>, String> {
    let mut eas = EasClient::new(client, source)?;
    eas.provision().await?;
    let folders = eas.list_calendar_folders().await?;
    let mut events = Vec::new();
    for folder in folders {
        events.extend(eas.fetch_folder_events(&folder).await?);
    }
    let ics = events_to_ics(&events);
    parse_ics_between(&ics, &source.id, &source.name, day_start, day_end, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eas_time(value: DateTime<Utc>) -> String {
        value.format("%Y%m%dT%H%M%SZ").to_string()
    }

    fn local_day_window(
        moment: DateTime<Utc>,
    ) -> (DateTime<Local>, DateTime<Local>, DateTime<Local>) {
        let now = moment.with_timezone(&Local);
        let date = now.date_naive();
        let start = Local
            .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight"))
            .earliest()
            .expect("local midnight");
        let next = date.succ_opt().expect("next date");
        let end = Local
            .from_local_datetime(&next.and_hms_opt(0, 0, 0).expect("midnight"))
            .earliest()
            .expect("next local midnight");
        (start, end, now)
    }

    fn sample_event(start: &str, end: &str, recurrence: Option<EasRecurrence>) -> EasEvent {
        EasEvent {
            uid: "uid-1".into(),
            subject: "每周例会".into(),
            start: start.into(),
            end: end.into(),
            all_day: false,
            location: Some("会议室".into()),
            recurrence,
        }
    }

    #[test]
    fn wbxml_round_trips_sync_request() {
        let document = sync_request("sync-key", "10001002");
        let nodes = parse_wbxml(&document).unwrap();
        let sync = find_in_nodes(&nodes, PAGE_AIRSYNC, AIRSYNC_SYNC).unwrap();
        assert_eq!(
            field_text(sync, PAGE_AIRSYNC, AIRSYNC_COLLECTION_ID).as_deref(),
            Some("10001002")
        );
        assert_eq!(
            field_text(sync, PAGE_AIRSYNC, AIRSYNC_SYNC_KEY).as_deref(),
            Some("sync-key")
        );
    }

    #[test]
    fn consecutive_eas_times_land_today() {
        let target = Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap();
        let events = vec![sample_event(
            &eas_time(target),
            &eas_time(target + chrono::Duration::hours(1)),
            None,
        )];
        let ics = events_to_ics(&events);
        let (start, end, now) = local_day_window(target);
        let items = parse_ics_between(&ics, "eas", "企业微信", start, end, now).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "每周例会");
        assert_eq!(items[0].source_name, "企业微信");
    }

    #[test]
    fn expands_eas_weekly_recurrence_by_day_mask() {
        let recurrence = EasRecurrence {
            kind: Some(1),
            until: Some("20261231T000000Z".into()),
            day_of_week: Some(8), // Wednesday
            ..Default::default()
        };
        // Master starts on Wednesday 2026-12-02 12:00 UTC; target is two weeks later.
        let start_utc = Utc.with_ymd_and_hms(2026, 12, 2, 12, 0, 0).unwrap();
        let target = Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap();
        let events = vec![sample_event(
            &eas_time(start_utc),
            &eas_time(start_utc + chrono::Duration::hours(1)),
            Some(recurrence),
        )];
        let ics = events_to_ics(&events);
        assert!(ics.contains("RRULE:FREQ=WEEKLY;BYDAY=WE;UNTIL=20261231T000000Z"));
        let (start, end, now) = local_day_window(target);
        let items = parse_ics_between(&ics, "eas", "企业微信", start, end, now).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "每周例会");
    }

    #[test]
    fn converts_eas_all_day_event_to_local_date() {
        let target = Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap();
        let local_date = target.with_timezone(&Local).date_naive();
        let mut event = sample_event(
            &eas_time(target),
            &eas_time(target + chrono::Duration::hours(24)),
            None,
        );
        event.all_day = true;
        event.subject = "全天休假".into();
        let ics = events_to_ics(&[event]);
        assert!(ics.contains(&format!("DTSTART;VALUE=DATE:{}", local_date.format("%Y%m%d"))));
        let (start, end, now) = local_day_window(target);
        let items = parse_ics_between(&ics, "eas", "企业微信", start, end, now).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].is_all_day);
        assert_eq!(items[0].title, "全天休假");
    }

    #[test]
    fn normalizes_exchange_server_to_active_sync_endpoint() {
        assert_eq!(
            active_sync_endpoint("wecom.work").unwrap(),
            "https://wecom.work/Microsoft-Server-ActiveSync"
        );
        assert_eq!(
            active_sync_endpoint("https://wecom.work/Microsoft-Server-ActiveSync").unwrap(),
            "https://wecom.work/Microsoft-Server-ActiveSync"
        );
    }

}
