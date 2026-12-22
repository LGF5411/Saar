//! Телефон по домашнему Wi-Fi: адрес этого ПК в домашней сети и разрешение брандмауэра Windows.
use crate::lang::either;
use crate::phone::{Adapter, PORTS};
use std::net::Ipv4Addr;
use windows::core::{Result, BSTR};
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, VARIANT_TRUE};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, NetFwPolicy2, NetFwRule, NET_FW_ACTION_ALLOW, NET_FW_PROFILE2_ALL, NET_FW_PROFILE_TYPE2, NET_FW_RULE_DIR_IN,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN, SOCKET_ADDRESS};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// Правило в брандмауэре — под этим именем его видно в «Мониторе брандмауэра Защитника Windows». По имени правило и ищется, поэтому
/// оно одно на оба языка: сменил язык — разрешать заново не нужно.
const RULE: &str = "Saar: телефон по Wi-Fi";
const TCP: i32 = 6;

/// Сетевые карты с адресами IPv4.
pub fn adapters() -> Vec<Adapter> {
    let mut size = 16 * 1024u32;
    for _ in 0..4 {
        // u64 — чтобы таблица лежала по нужной границе.
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let first = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let code = unsafe { GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(first), &mut size) };
        if code == ERROR_BUFFER_OVERFLOW.0 {
            continue;
        }
        let mut out = Vec::new();
        let mut at = if code == 0 { first.cast_const() } else { std::ptr::null() };
        while !at.is_null() {
            // Список живёт в buf, а он — до конца этого прохода.
            let a = unsafe { &*at };
            let mut unicast = a.FirstUnicastAddress.cast_const();
            while !unicast.is_null() {
                let u = unsafe { &*unicast };
                if let Some(ip) = ipv4(&u.Address) {
                    out.push(Adapter {
                        name: unsafe { a.Description.to_string() }.unwrap_or_default(),
                        kind: a.IfType,
                        up: a.OperStatus == IfOperStatusUp,
                        gateway: !a.FirstGatewayAddress.is_null(),
                        metric: a.Ipv4Metric,
                        ip,
                    });
                }
                unicast = u.Next;
            }
            at = a.Next;
        }
        return out;
    }
    Vec::new()
}

fn ipv4(address: &SOCKET_ADDRESS) -> Option<Ipv4Addr> {
    let any = address.lpSockaddr;
    if any.is_null() || unsafe { (*any).sa_family } != AF_INET {
        return None;
    }
    let v4 = unsafe { &*any.cast::<SOCKADDR_IN>() };
    Some(Ipv4Addr::from(u32::from_be(unsafe { v4.sin_addr.S_un.S_addr })))
}

fn policy() -> Result<INetFwPolicy2> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
    }
}

/// Пустит ли брандмауэр Windows телефон к Saar: ok — да, none — нужно разрешение, blocked — включено «Блокировать все входящие».
/// Пока ответ не ok, порт не открываем: иначе Windows сама спросит про брандмауэр посреди дела.
pub fn phone_wall(exe: &str) -> &'static str {
    let look = || -> Result<&'static str> {
        let policy = policy()?;
        let now = unsafe { policy.CurrentProfileTypes()? };
        let on = [1, 2, 4].into_iter().filter(|p| now & p != 0).map(NET_FW_PROFILE_TYPE2);
        let mut guarded = false;
        for profile in on {
            unsafe {
                if policy.get_FirewallEnabled(profile)?.as_bool() {
                    guarded = true;
                    if policy.get_BlockAllInboundTraffic(profile)?.as_bool() {
                        return Ok("blocked");
                    }
                }
            }
        }
        if !guarded {
            return Ok("ok");
        }
        let rule = unsafe { policy.Rules()?.Item(&BSTR::from(RULE)) };
        Ok(match rule {
            Ok(rule) if fits(&rule, exe, now)? => "ok",
            _ => "none",
        })
    };
    look().unwrap_or("none")
}

/// Правило наше, включено и подходит этой копии Saar и нынешней сети.
fn fits(rule: &INetFwRule, exe: &str, profiles: i32) -> Result<bool> {
    unsafe {
        Ok(rule.Enabled()?.as_bool()
            && rule.Action()? == NET_FW_ACTION_ALLOW
            && rule.Direction()? == NET_FW_RULE_DIR_IN
            && rule.Protocol()? == TCP
            && rule.Profiles()? & profiles == profiles
            && rule.LocalPorts()?.to_string() == ports()
            && rule.ApplicationName()?.to_string().eq_ignore_ascii_case(exe))
    }
}

fn ports() -> String {
    format!("{}-{}", PORTS.start(), PORTS.end())
}

/// Разрешить телефону подключаться: входящие только к этой копии Saar, только на её порты и только из своей сети.
/// Нужны права администратора: вызывает копия Saar, запущенная через окно «Разрешить этому приложению…».
pub fn phone_wall_open(exe: &str) -> std::result::Result<(), u32> {
    let open = || -> Result<()> {
        let rules = unsafe { policy()?.Rules()? };
        unsafe {
            // Прежнее правило — от копии в другой папке или выключенное.
            while rules.Item(&BSTR::from(RULE)).is_ok() {
                rules.Remove(&BSTR::from(RULE))?;
            }
            let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
            rule.SetName(&BSTR::from(RULE))?;
            rule.SetDescription(&BSTR::from(either(
                "Файлы и текст с телефона: страница Saar видна только в домашней сети и только по коду с экрана.",
                "Files and text from a phone: the Saar page is visible only on your home network and only with the code on the screen.",
            )))?;
            rule.SetApplicationName(&BSTR::from(exe))?;
            rule.SetProtocol(TCP)?;
            rule.SetLocalPorts(&BSTR::from(ports()))?;
            rule.SetRemoteAddresses(&BSTR::from("LocalSubnet"))?;
            rule.SetDirection(NET_FW_RULE_DIR_IN)?;
            rule.SetAction(NET_FW_ACTION_ALLOW)?;
            // Домашнюю сеть Windows часто считает «общедоступной», поэтому — для всех видов сетей.
            rule.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
            rule.SetEnabled(VARIANT_TRUE)?;
            rules.Add(&rule)
        }
    };
    open().map_err(|e| e.code().0 as u32)
}
