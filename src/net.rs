use super::*;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn network_error() -> String {
    format!("WinHTTP {}", unsafe {
        windows_sys::Win32::Foundation::GetLastError()
    })
}
fn handle(h: *mut c_void) -> Result<Handle, String> {
    if h.is_null() {
        Err(network_error())
    } else {
        Ok(Handle(h))
    }
}
fn request(route: &str) -> Result<Vec<u8>, String> {
    get("query2.finance.yahoo.com", route)
}
pub fn latest() -> Result<String, String> {
    let bytes = get(
        "api.github.com",
        "/repos/justeric-sudo/ReelWatch-Rust/releases/latest",
    )?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid release")?;
    v["tag_name"]
        .as_str()
        .map(str::to_owned)
        .ok_or("Missing version".into())
}
fn get(host: &str, route: &str) -> Result<Vec<u8>, String> {
    unsafe {
        let agent=wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36");
        let session = handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 4000, 5000, 5000, 7000);
        let conn = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let path = wide(route);
        let req = handle(WinHttpOpenRequest(
            conn.0,
            null(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(network_error());
        }
        let mut code = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut code as *mut u32).cast(),
            &mut size,
            null_mut(),
        );
        if code != 200 {
            return Err(format!("HTTP {code}"));
        }
        let mut bytes = vec![];
        let mut buf = [0u8; 8192];
        while bytes.len() < 1048576 {
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), 8192, &mut n) == 0 {
                return Err(network_error());
            }
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        Ok(bytes)
    }
}
pub fn fetch(s: &str) -> Result<Quote, String> {
    if symbol(s).as_deref() != Some(s) {
        return Err("Invalid code".into());
    }
    let bytes = request(&format!("/v8/finance/chart/{s}?interval=1d&range=1y"))?;
    parse(&bytes, s).ok_or_else(|| "No quote".into())
}
pub fn search(s: &str) -> Result<Vec<Stock>, String> {
    let query: String = s.bytes().map(|x| format!("%{x:02X}")).collect();
    let raw = request(&format!(
        "/v1/finance/search?q={query}&quotesCount=20&newsCount=0"
    ))?;
    search_results(&raw)
}
