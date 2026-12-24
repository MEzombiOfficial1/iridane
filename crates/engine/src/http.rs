use crate::device::Outcome;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

const LARGEST: usize = 64 << 20;

pub fn local(host: &str, port: u16, path: &str) -> Outcome<Vec<u8>> {
    let text = |e: std::io::Error| e.to_string();
    let target = (host, port).to_socket_addrs().map_err(text)?.next().ok_or("address not found")?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_millis(1500)).map_err(text)?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).map_err(text)?;
    write!(stream, "GET {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n").map_err(text)?;
    let mut reply = vec![];
    stream.take(1 << 20).read_to_end(&mut reply).map_err(text)?;
    let split = reply.windows(4).position(|w| w == b"\r\n\r\n").ok_or("unexpected reply")?;
    if !reply[..split].starts_with(b"HTTP/1.") || reply.get(9..12) != Some(b"200") {
        return Err("request failed".into());
    }
    Ok(reply.split_off(split + 4))
}

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn handle(raw: *mut core::ffi::c_void) -> Outcome<Handle> {
    if raw.is_null() { Err(windows::core::Error::from_win32().to_string()) } else { Ok(Handle(raw)) }
}

pub fn secure(host: &str, port: u16, path: &str, own_certificate: bool, mut progress: impl FnMut(usize) -> bool) -> Outcome<Vec<u8>> {
    let text = |e: windows::core::Error| e.to_string();
    unsafe {
        let access = if own_certificate { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
        let session = handle(WinHttpOpen(w!("iridane"), access, PCWSTR::null(), PCWSTR::null(), 0))?;
        let wait = if own_certificate { 800 } else { 10_000 };
        WinHttpSetTimeouts(session.0, wait, wait, wait, wait * 2).map_err(text)?;
        let link = handle(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let request = handle(WinHttpOpenRequest(link.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if own_certificate {
            let flags = SECURITY_FLAG_IGNORE_UNKNOWN_CA | SECURITY_FLAG_IGNORE_CERT_CN_INVALID | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID;
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_SECURITY_FLAGS, Some(&flags.to_ne_bytes())).map_err(text)?;
        }
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(text)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(text)?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&raw mut status).cast()), &mut size, std::ptr::null_mut()).map_err(text)?;
        if status != 200 {
            return Err(format!("server answered {status}"));
        }
        let mut body = vec![];
        let mut part = vec![0; 64 << 10];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read).map_err(text)?;
            if read == 0 {
                return Ok(body);
            }
            body.extend(&part[..read as usize]);
            if body.len() > LARGEST || !progress(body.len()) {
                return Err("stopped".into());
            }
        }
    }
}
