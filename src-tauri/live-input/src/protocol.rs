//! Messages to the input method, one JSON object per line. Mirrors
//! `macos-input-method/Sources/HandyInputCore/Protocol.swift`.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request<'a> {
    #[serde(rename_all = "camelCase")]
    Begin {
        allow_line_breaks: bool,
    },
    Update {
        settled: &'a str,
        changing: &'a str,
    },
    Cancel,
    End,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Active,
    Ended,
    NoField,
    Busy,
    Starting,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EndReason {
    Focus,
    Rejected,
    Edited,
    Secure,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: Status,
    pub reason: Option<EndReason>,
    pub app: Option<String>,
}
