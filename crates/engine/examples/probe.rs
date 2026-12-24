use lights::drivers::survey;
use std::collections::HashSet;

fn main() {
    let api = hidapi::HidApi::new().unwrap();
    for info in api.device_list() {
        println!("{:04x}:{:04x} page {:04x} usage {:04x} {}", info.vendor_id(), info.product_id(), info.usage_page(), info.usage(), info.product_string().unwrap_or(""));
    }
    let found = survey(&HashSet::new()).unwrap();
    for device in &found.found {
        println!("\n{} [{}]", device.name, device.id);
        for zone in device.driver.zones() {
            println!("  {} {} {}", zone.name, zone.leds, if zone.header { "header" } else { "" });
        }
    }
    found.problems.iter().for_each(|p| println!("\n{p}"));
}
