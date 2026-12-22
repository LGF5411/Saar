//! Раздачи: какие игры сейчас отдают бесплатно и насовсем в Epic Games Store и Steam.
//!
//! Спрашиваем только сами магазины, без сайтов-посредников: у Epic — список раздач, который показывает его же
//! страница «Бесплатные игры», у Steam — поиск со скидкой 100 % и дата конца скидки. Адреса зашиты здесь,
//! ссылки наружу собираются из номеров и коротких имён — подсунуть чужой адрес ответом нельзя.
//! Временно бесплатные выходные и всегда бесплатные игры сюда не попадают.

use serde::Serialize;
use serde_json::Value;

const EPIC: &str = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions";
const EPIC_PAGE: &str = "https://store.epicgames.com";
/// Поиск Steam: только игры (category1=998), со скидкой, цена сейчас — ноль.
const STEAM: &str = "https://store.steampowered.com/search/results/?query&start=0&count=50&maxprice=free&specials=1&category1=998&infinite=1";
const STEAM_ITEMS: &str = "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/";
const STEAM_IMAGES: &str = "https://shared.akamai.steamstatic.com/store_item_assets/";
/// Больше от одного магазина не показываем: это уже не раздача, а сбой.
const MAX: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Free {
    /// epic · steam
    pub store: &'static str,
    /// Одинаковый, пока идёт эта раздача: «epic:74af…:1766332800000».
    pub id: String,
    pub title: String,
    /// Страница игры в магазине.
    pub url: String,
    /// Она же в программе Steam (steam://…), если Steam стоит.
    pub app: String,
    /// Обложка — картинка с сервера магазина.
    pub image: String,
    /// С какого и по какое время бесплатно: миллисекунды Unix, 0 — неизвестно.
    pub from: i64,
    pub to: i64,
    /// Обычная цена словами магазина («$19.99»); пусто — неизвестна.
    pub was: String,
    /// Магазин ещё не сказал, что это за игра.
    pub secret: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub list: Vec<Free>,
    /// Какие магазины не ответили: { "epic": "нет связи…" }.
    pub errors: std::collections::BTreeMap<&'static str, String>,
}

/// Спросить оба магазина. `country` — страна Windows («EE»): у Epic от неё зависит, что доступно.
pub fn free_games(country: &str) -> Found {
    let country = country.to_ascii_uppercase();
    let country = if country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase()) { country } else { "US".into() };
    let epic = std::thread::spawn(move || {
        let url = format!("{EPIC}?locale=en-US&country={country}&allowCountries={country}");
        crate::update::fetch(&url, "Epic").and_then(|json| parse_epic(&json))
    });
    let steam = crate::update::fetch(STEAM, "Steam").and_then(|json| parse_steam(&json)).map(|mut list| {
        // Когда скидка кончится и обложка — отдельным вопросом; не ответили — раздача всё равно показывается.
        if !list.is_empty() {
            if let Ok(json) = crate::update::fetch(&steam_items_url(&list), "Steam") {
                steam_details(&mut list, &json);
            }
        }
        list
    });
    let mut found = Found::default();
    for (store, got) in [("epic", epic.join().unwrap_or_else(|_| Err(crate::say!("сбой", "it failed")))), ("steam", steam)] {
        match got {
            Ok(list) => found.list.extend(list),
            Err(why) => {
                found.errors.insert(store, why);
            }
        }
    }
    found
}

/* ---------- Epic ---------- */

/// Раздачи из ответа Epic: идущие и объявленные. Скидочные предложения из того же ответа пропускаются:
/// «бесплатно» у Epic — это discountPercentage = 0 (платить 0 % цены).
pub fn parse_epic(json: &str) -> Result<Vec<Free>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| crate::say!("ответ Epic не разобрался: {e}", "could not read the answer from Epic: {e}"))?;
    let items = v["data"]["Catalog"]["searchStore"]["elements"].as_array().ok_or_else(|| crate::say!("в ответе Epic нет списка раздач", "Epic sent no list of free games"))?;
    let mut out: Vec<Free> = Vec::new();
    for item in items {
        let title = item["title"].as_str().unwrap_or("").trim();
        let id = item["id"].as_str().unwrap_or("");
        if title.is_empty() || id.is_empty() {
            continue;
        }
        let promos = &item["promotions"];
        for group in ["promotionalOffers", "upcomingPromotionalOffers"].iter().filter_map(|k| promos[*k].as_array()).flatten() {
            for offer in group["promotionalOffers"].as_array().into_iter().flatten() {
                if offer["discountSetting"]["discountPercentage"].as_f64() != Some(0.0) {
                    continue;
                }
                let from = offer["startDate"].as_str().and_then(iso_ms).unwrap_or(0);
                let to = offer["endDate"].as_str().and_then(iso_ms).unwrap_or(0);
                let secret = title.to_lowercase().starts_with("mystery game") || epic_slug(item).is_none();
                let was = item["price"]["totalPrice"]["originalPrice"].as_u64().unwrap_or(0);
                out.push(Free {
                    store: "epic",
                    id: format!("epic:{id}:{from}"),
                    title: title.chars().take(90).collect(),
                    url: epic_url(item, secret),
                    image: epic_image(item),
                    from,
                    to,
                    was: if was > 0 { item["price"]["totalPrice"]["fmtPrice"]["originalPrice"].as_str().unwrap_or("").chars().take(16).collect() } else { String::new() },
                    secret,
                    ..Default::default()
                });
            }
        }
    }
    out.sort_by_key(|f| f.from);
    out.dedup_by(|a, b| a.id == b.id);
    out.truncate(MAX);
    Ok(out)
}

/// Короткое имя страницы игры. urlSlug не берём: у игр-сюрпризов там служебное имя, такой страницы нет.
fn epic_slug(item: &Value) -> Option<String> {
    let mapped = |v: &Value| v.as_array().and_then(|l| l.iter().find_map(|m| m["pageSlug"].as_str().map(str::to_string)));
    [mapped(&item["offerMappings"]), mapped(&item["catalogNs"]["mappings"]), item["productSlug"].as_str().map(str::to_string)]
        .into_iter()
        .flatten()
        .map(|s| s.trim_end_matches("/home").to_string())
        .find(|s| !s.is_empty() && s.len() < 120 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

fn epic_url(item: &Value, secret: bool) -> String {
    let bundle = item["offerType"].as_str() == Some("BUNDLE") || item["categories"].as_array().is_some_and(|l| l.iter().any(|c| c["path"].as_str() == Some("bundles")));
    match epic_slug(item).filter(|_| !secret) {
        Some(slug) => format!("{EPIC_PAGE}/{}/{slug}", if bundle { "bundles" } else { "p" }),
        None => format!("{EPIC_PAGE}/free-games"),
    }
}

/// Широкая обложка; нет её — какая есть. Только с серверов Epic.
fn epic_image(item: &Value) -> String {
    let all = item["keyImages"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let own = |url: &str| {
        let host = url.strip_prefix("https://").and_then(|r| r.split('/').next()).unwrap_or("");
        host.ends_with(".epicgames.com") || host.ends_with(".unrealengine.com")
    };
    ["OfferImageWide", "DieselStoreFrontWide", "featuredMedia", "Thumbnail", "OfferImageTall"]
        .iter()
        .find_map(|kind| all.iter().find(|i| i["type"].as_str() == Some(kind)).and_then(|i| i["url"].as_str()))
        .filter(|url| own(url))
        .map(|url| url.replace(' ', "%20"))
        .unwrap_or_default()
}

/* ---------- Steam ---------- */

/// Раздачи Steam — скидка ровно 100 %.
pub fn parse_steam(json: &str) -> Result<Vec<Free>, String> {
    steam_rows(json, |discount| discount == 100)
}

/// Строки поиска Steam: каждая — ссылка с номером игры, названием, скидкой и прежней ценой.
fn steam_rows(json: &str, wanted: impl Fn(u32) -> bool) -> Result<Vec<Free>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| crate::say!("ответ Steam не разобрался: {e}", "could not read the answer from Steam: {e}"))?;
    let html = v["results_html"].as_str().ok_or_else(|| crate::say!("в ответе Steam нет списка игр", "Steam sent no list of games"))?;
    let mut out: Vec<Free> = Vec::new();
    for row in html.split("<a ").skip(1) {
        // У наборов номеров несколько через запятую — это не одна игра.
        let Some(id) = between(row, "data-ds-appid=\"", "\"").and_then(|s| s.parse::<u32>().ok()) else { continue };
        let discount = between(row, "data-discount=\"", "\"").and_then(|s| s.parse().ok()).unwrap_or(if row.contains(">-100%<") { 100 } else { 0 });
        let title = between(row, "class=\"title\">", "</span>").map(unescape).unwrap_or_default();
        if !wanted(discount) || title.is_empty() || out.iter().any(|f| f.id == format!("steam:{id}")) {
            continue;
        }
        out.push(Free {
            store: "steam",
            id: format!("steam:{id}"),
            title: title.chars().take(90).collect(),
            url: format!("https://store.steampowered.com/app/{id}/"),
            app: format!("steam://store/{id}"),
            image: format!("{STEAM_IMAGES}steam/apps/{id}/header.jpg"),
            was: between(row, "discount_original_price\">", "<").map(unescape).unwrap_or_default().chars().take(16).collect(),
            ..Default::default()
        });
        if out.len() == MAX {
            break;
        }
    }
    Ok(out)
}

fn steam_items_url(list: &[Free]) -> String {
    let ids: Vec<Value> = list.iter().filter_map(|f| f.id.strip_prefix("steam:")?.parse::<u32>().ok()).map(|id| serde_json::json!({ "appid": id })).collect();
    let ask = serde_json::json!({
        "ids": ids,
        "context": { "language": "english", "country_code": "US" },
        "data_request": { "include_assets": true, "include_all_purchase_options": true }
    });
    let query: String = ask.to_string().bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("{STEAM_ITEMS}?input_json={query}")
}

/// Когда кончится скидка (free_to_keep_ends или конец скидки у бесплатного варианта) и настоящая обложка:
/// у новых игр она лежит в папке со случайным именем.
pub fn steam_details(list: &mut Vec<Free>, json: &str) {
    steam_ends(list, json, |pct, price| pct == Some(100) || price == Some(0));
}

fn steam_ends(list: &mut Vec<Free>, json: &str, wanted: impl Fn(Option<u64>, Option<i64>) -> bool) {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return };
    for item in v["response"]["store_items"].as_array().into_iter().flatten() {
        let Some(id) = item["appid"].as_u64().or_else(|| item["id"].as_u64()) else { continue };
        let Some(f) = list.iter_mut().find(|f| f.id == format!("steam:{id}")) else { continue };
        let options = item["purchase_options"].as_array().into_iter().flatten().chain(std::iter::once(&item["best_purchase_option"]));
        let ends = options
            .filter(|o| wanted(o["discount_pct"].as_u64(), num(&o["final_price_in_cents"])) || o["free_to_keep_ends"].is_u64())
            .flat_map(|o| {
                let sale = o["active_discounts"].as_array().into_iter().flatten().filter_map(|d| num(&d["discount_end_date"]));
                sale.chain(num(&o["free_to_keep_ends"])).collect::<Vec<_>>()
            })
            .max();
        if let Some(end) = ends.filter(|e| *e > 1_600_000_000) {
            f.to = end * 1000;
        }
        let assets = &item["assets"];
        let name = assets["header"].as_str().filter(|n| safe_asset(n));
        if let (Some(format), Some(name)) = (assets["asset_url_format"].as_str().filter(|n| safe_asset(n)), name) {
            f.image = format!("{STEAM_IMAGES}{}", format.replace("${FILENAME}", name));
        }
    }
}

/// Число или число строкой: Steam пишет цены как "0".
fn num(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

fn safe_asset(s: &str) -> bool {
    s.len() < 200 && !s.contains("..") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-?=${}".contains(&b))
}

/* ---------- мелочи ---------- */

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let len = text[from..].find(end)?;
    Some(text[from..from + len].trim())
}

/// Знаки HTML в названии: «&amp;» → «&», «&#8482;» → «™».
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e <= 8);
        let sign = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "reg" => Some('®'),
            "trade" => Some('™'),
            code => {
                let digits = code.strip_prefix('#')?;
                let n = match digits.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => digits.parse().ok()?,
                };
                char::from_u32(n)
            }
        });
        match (sign, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// «2026-12-22T16:00:00.000Z» → миллисекунды Unix.
fn iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |from: usize, to: usize| s.get(from..to).and_then(|x| x.parse::<i64>().ok());
    let (y, m, d, h, min, sec) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 || sec > 60 {
        return None;
    }
    // Дни от 1970-01-01 по григорианскому календарю (Howard Hinnant, days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some((days * 86_400 + h * 3600 + min * 60 + sec) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn epic(elements: Value) -> String {
        serde_json::json!({ "data": { "Catalog": { "searchStore": { "elements": elements } } } }).to_string()
    }
    fn promo(from: &str, to: &str, pct: u32) -> Value {
        serde_json::json!([{ "promotionalOffers": [{ "startDate": from, "endDate": to, "discountSetting": { "discountType": "PERCENTAGE", "discountPercentage": pct } }] }])
    }

    #[test]
    fn dates() {
        assert_eq!(iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(iso_ms("2026-12-22T16:00:00.000Z"), Some(1_797_955_200_000));
        assert_eq!(iso_ms("2024-02-29T23:59:59Z"), Some(1_709_251_199_000));
        assert_eq!(iso_ms("2026-13-01T00:00:00Z"), None);
        assert_eq!(iso_ms("скоро"), None);
    }

    /// Так Epic отвечал 21.12.2026: игра дня уже открыта, следующая — сюрприз без страницы.
    #[test]
    fn epic_holiday_answer() {
        let json = epic(serde_json::json!([
            { "title": "Mystery Game 7 - Holiday Sale 2026", "id": "b247", "offerType": "OTHERS", "productSlug": "[]", "urlSlug": "holidaysale-mysterygame7-2026",
              "keyImages": [{ "type": "OfferImageWide", "url": "https://cdn1.epicgames.com/offer/gift box.jpg" }],
              "catalogNs": { "mappings": [] }, "offerMappings": [], "price": { "totalPrice": { "originalPrice": 0, "discountPrice": 0 } },
              "promotions": { "promotionalOffers": [], "upcomingPromotionalOffers": promo("2026-12-22T16:00:00.000Z", "2026-12-23T16:00:00.000Z", 0) } },
            { "title": "Demonic Mahjong", "id": "74af", "offerType": "OTHERS", "productSlug": "demonic-mahjong-b2778d", "urlSlug": "holidaysale-mysterygame6-2026",
              "keyImages": [{ "type": "VaultClosed", "url": "https://cdn1.epicgames.com/x.jpg" }, { "type": "OfferImageWide", "url": "https://cdn1.epicgames.com/offer/dm.jpg" }],
              "catalogNs": { "mappings": [] }, "offerMappings": [], "price": { "totalPrice": { "originalPrice": 0, "discountPrice": 0 } },
              "promotions": { "promotionalOffers": promo("2026-12-21T16:00:00.000Z", "2026-12-22T16:00:00.000Z", 0), "upcomingPromotionalOffers": [] } }
        ]));
        let list = parse_epic(&json).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].title.as_str(), list[0].url.as_str(), list[0].secret), ("Demonic Mahjong", "https://store.epicgames.com/p/demonic-mahjong-b2778d", false));
        assert_eq!((list[0].from, list[0].to), (1_797_868_800_000, 1_797_955_200_000));
        assert_eq!(list[0].image, "https://cdn1.epicgames.com/offer/dm.jpg");
        assert!(list[0].was.is_empty());
        assert_eq!((list[1].url.as_str(), list[1].secret), ("https://store.epicgames.com/free-games", true));
        assert_eq!(list[1].image, "https://cdn1.epicgames.com/offer/gift%20box.jpg");
    }

    #[test]
    fn epic_ordinary_answer() {
        let json = epic(serde_json::json!([
            // Обычная раздача недели: со страницей и ценой.
            { "title": "Game", "id": "a", "offerType": "BASE_GAME", "productSlug": "game/home", "offerMappings": [{ "pageSlug": "game-1a2b", "pageType": "productHome" }],
              "price": { "totalPrice": { "originalPrice": 1999, "discountPrice": 0, "fmtPrice": { "originalPrice": "$19.99" } } },
              "promotions": { "promotionalOffers": promo("2026-11-05T16:00:00.000Z", "2026-11-12T16:00:00.000Z", 0), "upcomingPromotionalOffers": [] } },
            // Просто скидка 60 % — не раздача.
            { "title": "Sale", "id": "b", "promotions": { "promotionalOffers": promo("2026-11-05T16:00:00.000Z", "2026-11-12T16:00:00.000Z", 40), "upcomingPromotionalOffers": [] } },
            // Всегда бесплатная — без акции.
            { "title": "Always", "id": "c", "promotions": null },
            // Набор живёт по другому адресу; картинка с чужого сервера не берётся.
            { "title": "Pack", "id": "d", "offerType": "BUNDLE", "productSlug": "pack", "keyImages": [{ "type": "Thumbnail", "url": "https://evil.example/x.jpg" }],
              "promotions": { "promotionalOffers": promo("2026-11-06T16:00:00.000Z", "2026-11-12T16:00:00.000Z", 0), "upcomingPromotionalOffers": [] } }
        ]));
        let list = parse_epic(&json).unwrap();
        assert_eq!(list.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["Game", "Pack"]);
        assert_eq!((list[0].url.as_str(), list[0].was.as_str()), ("https://store.epicgames.com/p/game-1a2b", "$19.99"));
        assert_eq!((list[1].url.as_str(), list[1].image.as_str()), ("https://store.epicgames.com/bundles/pack", ""));
        assert!(parse_epic("<html>").is_err() && parse_epic("{}").is_err());
    }

    #[test]
    fn epic_addresses_stay_epic() {
        let item = serde_json::json!({ "productSlug": "../../evil?x=", "offerMappings": [{ "pageSlug": "a b" }] });
        assert_eq!(epic_slug(&item), None);
        assert_eq!(epic_url(&item, false), "https://store.epicgames.com/free-games");
    }

    #[test]
    fn steam_answer() {
        let row = |id: &str, title: &str, discount: &str, was: &str| {
            format!(
                "<a href=\"https://store.steampowered.com/app/{id}/X/?snr=1\"\n data-ds-appid=\"{id}\" data-ds-itemkey=\"App_{id}\" class=\"search_result_row\">\
<div class=\"col search_name ellipsis\"><span class=\"title\">{title}</span></div>\
<div class=\"discount_block search_discount_block\" data-price-final=\"0\" data-discount=\"{discount}\"><div class=\"discount_pct\">-{discount}%</div>\
<div class=\"discount_prices\"><div class=\"discount_original_price\">{was}</div><div class=\"discount_final_price\">0,00€</div></div></div></a>"
            )
        };
        let html = [row("620", "Tom &amp; Jerry&#8482;", "100", "9,99€"), row("730", "Half off", "50", "5€"), row("1,2", "Bundle", "100", "1€"), row("620", "Tom", "100", "9,99€")].join("\n");
        let json = serde_json::json!({ "success": 1, "results_html": html, "total_count": 4, "start": 0 }).to_string();
        let mut list = parse_steam(&json).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].title.as_str(), list[0].was.as_str(), list[0].app.as_str()), ("Tom & Jerry™", "9,99€", "steam://store/620"));
        steam_details(
            &mut list,
            &serde_json::json!({ "response": { "store_items": [{ "appid": 620,
                "assets": { "asset_url_format": "steam/apps/620/${FILENAME}?t=1700", "header": "abc123/header.jpg" },
                "purchase_options": [
                    { "discount_pct": 20, "final_price_in_cents": "799", "active_discounts": [{ "discount_end_date": 1_999_999_999 }] },
                    { "discount_pct": 100, "final_price_in_cents": "0", "active_discounts": [{ "discount_end_date": 1_798_000_000 }] }] }] } })
            .to_string(),
        );
        assert_eq!(list[0].to, 1_798_000_000_000);
        assert_eq!(list[0].image, "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/620/abc123/header.jpg?t=1700");
        // Сейчас ничего не раздают — пустой список, а не ошибка.
        assert_eq!(parse_steam(r#"{"success":1,"results_html":"\r\n<!-- List Items -->\r\n","total_count":0}"#).unwrap(), vec![]);
        assert!(parse_steam("{}").is_err());
        assert!(steam_items_url(&list).starts_with("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json=%7B%22"));
    }

    #[test]
    fn html_signs() {
        assert_eq!(unescape("A &amp; B &#x27;C&#39; &reg;"), "A & B 'C' ®");
        assert_eq!(unescape("R&D & co; &unknown;"), "R&D & co; &unknown;");
    }
}

/// Настоящая сеть: `cargo test live_free -- --ignored --nocapture` — спросить магазины и показать, что разобралось.
#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn live_free() {
        let found = super::free_games("EE");
        println!("errors: {:?}", found.errors);
        for f in &found.list {
            println!("{f:#?}");
        }
        assert!(found.errors.is_empty());
    }

    /// Раздачи в Steam бывают не каждый день, а разбор нужен рабочий: на тех же ответах про обычные скидки
    /// видно, что номер, название, прежняя цена, конец скидки и обложка читаются.
    #[test]
    #[ignore]
    fn live_steam_format() {
        let any = super::STEAM.replace("&maxprice=free", "");
        let json = crate::update::fetch(&any, "Steam").unwrap();
        let mut list = super::steam_rows(&json, |discount| discount > 0).unwrap();
        list.truncate(5);
        assert!(list.len() == 5, "со скидкой прочитано {}", list.len());
        let json = crate::update::fetch(&super::steam_items_url(&list), "Steam").unwrap();
        super::steam_ends(&mut list, &json, |pct, _| pct.is_some_and(|p| p > 0));
        for f in &list {
            println!("{f:#?}");
        }
        assert!(list.iter().all(|f| !f.was.is_empty()), "прежняя цена не прочиталась");
        assert!(list.iter().any(|f| f.to > 0), "конец скидки не прочитался");
        assert!(list.iter().any(|f| f.image.contains("/header")), "обложка не прочиталась");
    }
}
