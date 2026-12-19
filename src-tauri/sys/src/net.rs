//! Связь: Wi-Fi и Bluetooth — включить или выключить, к какой сети подключён, что подключено по Bluetooth.
use crate::Radios;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};

fn radio_list() -> Vec<Radio> {
    Radio::GetRadiosAsync().and_then(|op| op.get()).map(|list| list.into_iter().collect()).unwrap_or_default()
}

/// Разрешено ли программам переключать радио (Параметры → Конфиденциальность → Радио).
fn access() -> bool {
    Radio::RequestAccessAsync().and_then(|op| op.get()).map(|s| s == RadioAccessStatus::Allowed).unwrap_or(false)
}

pub fn radios() -> Radios {
    let mut out = Radios { access: access(), ..Default::default() };
    for radio in radio_list() {
        let on = radio.State().map(|s| s == RadioState::On).unwrap_or(false);
        match radio.Kind() {
            Ok(k) if k == RadioKind::WiFi => out.wifi = Some(out.wifi.unwrap_or(false) || on),
            Ok(k) if k == RadioKind::Bluetooth => out.bluetooth = Some(out.bluetooth.unwrap_or(false) || on),
            _ => {}
        }
    }
    if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() {
        out.online = profile.GetNetworkConnectivityLevel().map(|l| l == NetworkConnectivityLevel::InternetAccess).unwrap_or(false);
        out.wlan = profile.IsWlanConnectionProfile().unwrap_or(false);
        out.network = profile.ProfileName().ok().map(|n| n.to_string()).filter(|n| !n.is_empty());
        if out.wlan {
            out.bars = profile.GetSignalBars().and_then(|b| b.Value()).ok();
        }
    }
    if out.bluetooth == Some(true) {
        out.devices = bluetooth_connected();
    }
    out
}

/// Подключённые сейчас устройства Bluetooth — обычные и Bluetooth LE.
fn bluetooth_connected() -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let selectors = [
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected),
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected),
    ];
    for selector in selectors.into_iter().flatten() {
        if let Ok(list) = DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|op| op.get()) {
            for info in &list {
                if let Ok(name) = info.Name() {
                    let name = name.to_string();
                    if !name.is_empty() && !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
    }
    names.truncate(6);
    names
}

/// Включить или выключить Wi-Fi или Bluetooth. None — такого модуля нет; Some(false) — Windows не разрешила.
pub fn set_radio(kind: &str, on: bool) -> Option<bool> {
    let want = if kind == "bluetooth" { RadioKind::Bluetooth } else { RadioKind::WiFi };
    let _ = access();
    let mut done = None;
    for radio in radio_list() {
        if radio.Kind().ok() != Some(want) {
            continue;
        }
        let status = radio.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|op| op.get());
        done = Some(done.unwrap_or(true) && matches!(status, Ok(s) if s == RadioAccessStatus::Allowed));
    }
    done
}
