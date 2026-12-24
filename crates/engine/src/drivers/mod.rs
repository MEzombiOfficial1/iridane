mod aura;
mod corsair;
#[cfg(feature = "demo")]
pub mod demo;
mod fusion;
mod lamps;
mod lianli;
mod logitech;
mod msi;
mod msi_boards;
mod nzxt;
pub mod openrgb;
mod razer;
mod razer_models;
mod via;
pub mod wled;

use crate::device::{Found, Outcome};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::collections::HashSet;

pub fn text<T, E: std::fmt::Display>(result: Result<T, E>) -> Outcome<T> {
    result.map_err(|e| e.to_string())
}

pub fn name(info: &DeviceInfo, fallback: &str) -> String {
    info.product_string().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(fallback).to_string()
}

fn id(info: &DeviceInfo) -> String {
    let serial = info.serial_number().map(str::trim).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_graphic()));
    match serial {
        Some(serial) => format!("{:04x}:{:04x}:{serial}", info.vendor_id(), info.product_id()),
        None => format!("{:04x}:{:04x}", info.vendor_id(), info.product_id()),
    }
}

struct Candidate {
    device: HidDevice,
    info: DeviceInfo,
}

type Probe = fn(&DeviceInfo) -> bool;
type Open = fn(Candidate) -> Outcome<Option<Found>>;

const NATIVE: [(Probe, Open); 9] = [
    (msi::matches, msi::open),
    (aura::matches, aura::open),
    (fusion::matches, fusion::open),
    (corsair::matches, corsair::open),
    (nzxt::matches, nzxt::open),
    (lianli::matches, lianli::open),
    (logitech::matches, logitech::open),
    (razer::matches, razer::open),
    (via::matches, via::open),
];

pub struct Survey {
    pub found: Vec<Found>,
    pub products: HashSet<(u16, u16)>,
    pub problems: Vec<String>,
}

pub fn survey(skip: &HashSet<String>) -> Outcome<Survey> {
    let api = text(HidApi::new())?;
    let mut survey = Survey { found: vec![], products: HashSet::new(), problems: vec![] };
    let mut ids: HashSet<String> = skip.clone();
    let mut attempt = |info: &DeviceInfo, open: Open, survey: &mut Survey| {
        let product = (info.vendor_id(), info.product_id());
        let known = id(info);
        if skip.contains(&known) {
            survey.products.insert(product);
            return;
        }
        let opened = text(info.open_device(&api)).and_then(|device| open(Candidate { device, info: info.clone() }));
        match opened {
            Ok(Some(mut found)) => {
                survey.products.insert(product);
                let mut unique = known.clone();
                let mut copy = 2;
                while !ids.insert(unique.clone()) {
                    unique = format!("{known}#{copy}");
                    copy += 1;
                }
                found.id = unique;
                survey.found.push(found);
            }
            Ok(None) => {}
            Err(problem) => survey.problems.push(format!("{} {:04x}:{:04x}: {problem}", name(info, "Device"), product.0, product.1)),
        }
    };
    for info in api.device_list() {
        if let Some((_, open)) = NATIVE.iter().find(|(matches, _)| matches(info)) {
            let several = corsair::matches(info) || nzxt::matches(info) || lianli::matches(info);
            let taken = survey.products.contains(&(info.vendor_id(), info.product_id())) && !several;
            if !taken {
                attempt(info, *open, &mut survey);
            }
        }
    }
    for info in api.device_list().filter(|info| lamps::matches(info)) {
        if !survey.products.contains(&(info.vendor_id(), info.product_id())) {
            attempt(info, lamps::open, &mut survey);
        }
    }
    Ok(survey)
}
