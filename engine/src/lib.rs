//! Trabaho o Bitag? — explainable trafficking-risk scorer for job offers.
//! Pure Rust, no dependencies, no I/O: the text never leaves the process (or the browser, as WASM).

/// Longest input we read; anything past this is ignored.
pub const MAX_CHARS: usize = 20_000;

pub struct Hit {
    /// UTF-16 offsets into the original text, so JavaScript can slice it directly.
    pub start: u32,
    pub end: u32,
    pub text: String,
}

pub struct Finding {
    pub id: &'static str,
    pub title: &'static str,
    pub why: &'static str,
    pub weight: f32,
    pub hits: Vec<Hit>,
}

pub struct Report {
    /// 0–100. A warning score, not a verdict.
    pub score: u8,
    pub level: &'static str,
    pub abroad: bool,
    pub findings: Vec<Finding>,
    pub licenses: Vec<String>,
}

/// Learned weights, written by `cargo run --example train`. Empty until a model has been trained.
mod weights;

struct Rule {
    id: &'static str,
    title: &'static str,
    why: &'static str,
    /// Expert weight from DMW/DFA/IACAT advisories. Used as-is until training,
    /// and as the starting belief that training adjusts.
    prior: f32,
    terms: &'static [&'static str],
}

pub const PRIOR_BIAS: f32 = -3.0;

const RULES: &[Rule] = &[
    Rule {
        id: "tourist_visa",
        title: "Asks you to leave as a tourist",
        why: "Real overseas workers leave with a work visa and an OEC or OFW Pass from DMW. Being told to fly out as a tourist and \"convert\" later is the most common way Filipinos are moved into scam compounds.",
        prior: 2.5,
        terms: &[
            "tourist visa", "tourist muna", "as a tourist", "as tourist", "bilang turista", "turista muna",
            "visit visa", "visa on arrival", "no need work visa", "walang work visa", "convert visa",
            "visa conversion", "change visa", "convert to working visa",
            // Being told to act like a tourist, or to use visa-free entry to look for work (DMW advisory, Nov 2026).
            "pose as a tourist", "pose as tourist", "as tourists", "pretend to be", "kunwari turista",
            "kunwari tourist", "magpanggap na turista", "magpanggap na tourist", "on-the-spot tourist",
            "on the spot tourist", "visa-free", "visa free",
        ],
    },
    Rule {
        id: "bypass",
        title: "Promises a way around DMW or immigration",
        why: "Anyone offering to skip the OEC, \"escort\" you past immigration or use a back door is asking you to leave without the protection that lets the government find and rescue you.",
        prior: 2.5,
        terms: &[
            "no need oec", "no oec", "walang oec", "hindi kailangan ng oec", "no need poea", "no need dmw",
            "no need ofw pass", "skip immigration", "airport escort", "escort sa airport", "may escort",
            "with escort", "kakilala sa immigration", "backdoor", "back door", "lusot sa immigration",
        ],
    },
    Rule {
        id: "destination",
        title: "Destination known for scam compounds",
        why: "Most Filipino trafficking victims repatriated in 2026 came from Cambodia, Myanmar and Malaysia, many forced to run online scams. A job here deserves extra checking.",
        prior: 2.2,
        terms: &[
            "cambodia", "kambodya", "myanmar", "burma", "laos", "myawaddy", "mae sot", "sihanoukville",
            "phnom penh", "poipet", "bavet", "golden triangle", "kk park", "shwe kokko",
        ],
    },
    Rule {
        id: "conflict_zone",
        title: "War zone or foreign military work",
        why: "In 2026 DMW and the Bureau of Immigration stopped dozens of Filipinos offered \"security\", \"cleaner\" or construction jobs in Russia that turned out to be military training for the war. Offers to join a foreign army are illegal recruitment.",
        prior: 2.2,
        terms: &[
            // Not bare "military"/"russian": real security-guard ads say "ex-military", others want Russian speakers.
            "russia", "ukraine", "military training", "military camp", "military work", "military-related",
            "russian army", "russian military", "foreign military", "join the army",
            "contract soldier", "soldier", "soldiers", "sundalo", "armed group", "border guard",
            "border guards", "bunker", "war zone", "conflict zone", "giyera",
        ],
    },
    Rule {
        id: "no_agency",
        title: "Says you don't need an agency",
        why: "Most jobs abroad must go through a DMW-licensed agency or an approved direct-hire. \"No agency, direct sa POEA\" posts are a common scam: DMW does not hire for private employers.",
        prior: 1.2,
        terms: &[
            "no agency", "walang agency", "without agency", "direct hire", "direct hiring", "direct employer",
            "direct sa poea", "direct sa dmw", "direct to poea", "direct to dmw",
        ],
    },
    Rule {
        id: "impersonation",
        title: "Uses the government's name to recruit",
        why: "Fake pages call themselves \"POEA Job Hiring\" or \"DMW Hiring\" to look official. DMW's only recruitment posts are its government-to-government programs on dmw.gov.ph.",
        prior: 1.5,
        terms: &[
            "poea job hiring", "poea jobs", "poea hiring", "poea trabaho", "dmw hiring", "dmw job hiring",
            "dmw jobs",
        ],
    },
    Rule {
        id: "passport_hold",
        title: "Someone wants to keep your passport",
        why: "An employer or recruiter holding your passport is a warning sign of forced labour. Your passport should stay with you.",
        prior: 2.2,
        terms: &[
            "hold your passport", "hold passport", "keep your passport", "surrender your passport",
            "surrender passport", "kunin ang passport", "kukunin ang passport", "ibigay ang passport",
            "isurrender ang passport", "company will keep",
        ],
    },
    Rule {
        id: "backdoor_route",
        title: "Southern back-door route",
        why: "Trips through Zamboanga, Tawi-Tawi or by boat to Sabah are a known route for leaving without passing immigration.",
        prior: 1.6,
        terms: &[
            "zamboanga", "tawi-tawi", "tawi tawi", "bongao", "sabah", "by boat", "sakay ng bangka", "via bangka",
        ],
    },
    Rule {
        id: "secrecy",
        title: "Asks you to keep it secret",
        why: "Legitimate employers have no reason to ask you to hide the offer from family or delete messages. Secrecy cuts you off from people who could help.",
        prior: 1.8,
        terms: &[
            "don't tell", "do not tell", "wag sabihin", "huwag sabihin", "wag ipaalam", "huwag ipaalam",
            "wag mong sabihin", "huwag mong sabihin", "keep this secret", "keep it secret", "keep it private",
            "delete this message", "delete our chat", "burahin mo", "secret lang",
        ],
    },
    Rule {
        id: "scam_work",
        title: "Job type used by scam hubs",
        why: "Scam compounds recruit for \"customer service\", \"chat support\", typing, crypto or online-casino work. These are real jobs too, so this alone is a weak sign.",
        prior: 0.9,
        terms: &[
            "customer service", "chat support", "chat agent", "chatter", "typing job", "typist", "fast typing",
            "fast typer", "crypto", "usdt", "forex", "online casino", "casino", "game tester", "data encoder",
            "online marketing", "telemarketing", "chinese boss", "chinese company", "kpi",
        ],
    },
    Rule {
        id: "free_everything",
        title: "Everything is free",
        why: "Free tickets, free housing and \"sagot lahat\" offers are bait. Recruiters later claim these as debt you must work off.",
        prior: 1.0,
        terms: &[
            "free ticket", "free airfare", "free plane ticket", "free flight", "libre pamasahe", "libreng pamasahe",
            "libre ticket", "libreng ticket", "sagot ang ticket", "sagot ng company", "sagot lahat",
            "all expenses paid", "free accommodation", "free food and accommodation", "libre lahat",
        ],
    },
    Rule {
        id: "fees",
        title: "Asks you to pay first",
        why: "Processing, training or reservation fees paid to a recruiter before deployment are a common scam. Ask DMW which fees are allowed.",
        // Kept, not learned: in the US training ads a "fee" is mostly a harmless application fee, while
        // recruiter-collected fees are the most common illegal-recruitment complaint DMW handles.
        prior: 1.6,
        terms: &[
            "processing fee", "training fee", "reservation fee", "medical fee", "bayad muna", "magbayad muna",
            "pay first", "cash bond", "downpayment", "down payment", "kaltas sa sahod", "salary deduction",
            // "Send payment to this GCash number" is DMW's own example of the scam (2025).
            "seminar fee", "visa fee", "application fee", "registration fee", "gcash", "g-cash", "send payment",
            // Plurals: matching is whole-word, so "processing fees" never matched "processing fee".
            "processing fees", "training fees", "reservation fees", "medical fees", "seminar fees", "visa fees",
            "application fees", "registration fees",
            // Real posts say "no placement fee", so these only count when not negated (see NEGATORS).
            "placement fee", "placement fees", "professional fee", "professional fees",
        ],
    },
    Rule {
        id: "urgency",
        title: "Pressure to decide fast",
        why: "\"Urgent, limited slots, fly next week\" leaves you no time to check the agency or tell your family.",
        prior: 0.8,
        terms: &[
            "urgent hiring", "urgent", "asap", "limited slots", "limited slot", "fly agad", "alis agad",
            "immediate deployment", "fly this week", "fly next week", "kailangan agad", "bukas na alis",
        ],
    },
    Rule {
        id: "passport_send",
        title: "Asks for your passport details up front",
        why: "Sending a passport photo to a stranger in chat exposes you to identity theft and lets them book you on a flight before you have checked them.",
        prior: 0.8,
        terms: &[
            "send your passport", "send passport", "passport copy", "copy of passport", "picture of your passport",
            "ipadala ang passport", "send mo passport", "send ng passport",
        ],
    },
    Rule {
        id: "off_platform",
        title: "Moves you to private chat",
        why: "Recruiters for scam compounds prefer Telegram, WhatsApp or private messages where there is no record and no company behind them.",
        prior: 0.6,
        terms: &[
            "telegram", "whatsapp", "wechat", "signal app", "pm me", "dm me", "pm only", "pm for details",
            "message me", "chat me",
        ],
    },
    Rule {
        id: "no_experience",
        title: "No experience or requirements",
        why: "Real overseas jobs check your skills and papers. \"Kahit walang experience\" for a high-paying job abroad is a lure.",
        prior: 0.5,
        terms: &[
            "no experience", "no exp", "walang experience", "kahit walang experience", "no experience needed",
            "no requirements", "walang requirements", "kahit hs grad", "kahit high school",
            "with or without license", "with or without experience", "any course", "kahit anong course",
            "kahit walang license", "no license needed",
        ],
    },
];

/// A fee mention within 4 words after one of these ("no placement fee", "walang processing fee") is a promise, not a demand.
const NEGATORS: &[&str] = &["no", "zero", "walang", "wala", "without", "not", "free", "never", "hindi", "di", "nor", "waived"];

fn negated(text: &str, s: usize) -> bool {
    text[..s].split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).rev().take(4).any(|w| NEGATORS.contains(&w))
}

const ABROAD_TERMS: &[&str] = &[
    "abroad", "overseas", "ofw", "ibang bansa", "deploy", "deployment", "work visa", "visa", "flight", "fly",
    "airport", "thailand", "bangkok", "malaysia", "dubai", "taiwan", "japan", "korea", "hong kong", "singapore",
    "canada", "australia", "new zealand", "europe", "uk", "germany", "italy", "poland", "croatia", "romania",
    "austria", "saudi", "qatar", "kuwait", "uae", "israel", "macau",
];

const LICENSE_KEYS: &[&str] = &[
    "license no", "license number", "license #", "lic no", "lic. no", "lic #", "dmw license", "poea license",
];

/// Signals found by code rather than a term list, with their expert priors.
const COMPUTED: &[(&str, f32)] = &[("high_pay", 0.6), ("too_good", 1.2), ("no_license", 0.8)];

/// Every signal the model has a weight for, in a fixed order (the trainer's feature order).
pub fn signal_ids() -> Vec<&'static str> {
    RULES.iter().map(|r| r.id).chain(COMPUTED.iter().map(|c| c.0)).collect()
}

/// The expert weight a signal starts from.
pub fn prior(id: &str) -> f32 {
    RULES.iter().find(|r| r.id == id).map(|r| r.prior)
        .or_else(|| COMPUTED.iter().find(|c| c.0 == id).map(|c| c.1))
        .unwrap_or_else(|| panic!("unknown signal {id}"))
}

/// The weight in use: learned if a model has been trained, otherwise the expert prior.
pub fn weight(id: &str) -> f32 {
    weights::WEIGHTS.iter().find(|w| w.0 == id).map_or_else(|| prior(id), |w| w.1)
}

pub fn bias() -> f32 {
    weights::BIAS.unwrap_or(PRIOR_BIAS)
}

/// How many labeled posts the weights were learned from (0 = expert priors only).
pub const TRAINED_ON: u32 = weights::TRAINED_ON;

/// Lowercased, whitespace-collapsed copy of the input that remembers where every byte came from.
struct Norm {
    text: String,
    /// For each byte of `text`: index into `chars`.
    map: Vec<u32>,
    /// Original chars: (byte start, byte end, utf16 start, utf16 end).
    chars: Vec<(usize, usize, u32, u32)>,
}

fn normalize(src: &str) -> Norm {
    let mut text = String::with_capacity(src.len());
    let mut map = Vec::with_capacity(src.len());
    let mut chars = Vec::with_capacity(src.len());
    let mut u16pos = 0u32;
    let mut prev_space = true;
    for (b, c) in src.char_indices() {
        let u16len = c.len_utf16() as u32;
        let idx = chars.len() as u32;
        chars.push((b, b + c.len_utf8(), u16pos, u16pos + u16len));
        u16pos += u16len;
        let n = if c.is_whitespace() {
            ' '
        } else if c == '\u{2019}' || c == '\u{2018}' {
            '\''
        } else {
            c.to_lowercase().next().unwrap_or(c)
        };
        if n == ' ' {
            if prev_space {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        let before = text.len();
        text.push(n);
        map.extend(std::iter::repeat_n(idx, text.len() - before));
    }
    Norm { text, map, chars }
}

impl Norm {
    fn hit(&self, src: &str, s: usize, e: usize) -> Hit {
        let first = self.chars[self.map[s] as usize];
        let last = self.chars[self.map[e - 1] as usize];
        Hit { start: first.2, end: last.3, text: src[first.0..last.1].to_string() }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

/// Every whole-word occurrence of `needle` in `hay`, as byte ranges.
fn find_all(hay: &str, needle: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    let step = needle.chars().next().map_or(1, char::len_utf8);
    while let Some(i) = hay[from..].find(needle) {
        let s = from + i;
        let e = s + needle.len();
        let before_ok = hay[..s].chars().next_back().is_none_or(|c| !is_word(c));
        let after_ok = hay[e..].chars().next().is_none_or(|c| !is_word(c));
        if before_ok && after_ok {
            out.push((s, e));
        }
        from = s + step;
    }
    out
}

/// Byte ranges for every term, sorted, with overlaps removed (longest-first wins at the same start).
fn match_terms(text: &str, terms: &[&str]) -> Vec<(usize, usize)> {
    let mut all: Vec<(usize, usize)> = terms.iter().flat_map(|t| find_all(text, t)).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut out: Vec<(usize, usize)> = Vec::new();
    for r in all {
        if out.last().is_none_or(|l| r.0 >= l.1) {
            out.push(r);
        }
    }
    out
}

/// Salary mentions of at least USD 1,000 or PHP 60,000 (e.g. "$1,500", "1500 usd", "₱80,000", "p80k", "80k php").
fn high_pay(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let starts_number = b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_digit() || b[i - 1] == b',' || b[i - 1] == b'.'));
        if !starts_number {
            i += 1;
            continue;
        }
        let s = i;
        let mut e = i;
        while e < b.len() && (b[e].is_ascii_digit() || ((b[e] == b',' || b[e] == b'.') && e + 1 < b.len() && b[e + 1].is_ascii_digit())) {
            e += 1;
        }
        let mut value: f64 = text[s..e].replace(',', "").parse().unwrap_or(0.0);
        let thousands = e < b.len() && b[e] == b'k' && (e + 1 == b.len() || !b[e + 1].is_ascii_alphanumeric());
        if thousands {
            value *= 1000.0;
            e += 1;
        }
        let before: String = text[..s].chars().rev().take(5).collect::<Vec<_>>().into_iter().rev().collect();
        let after: String = text[e..].chars().take(9).collect();
        let usd = before.contains('$') || before.contains("usd") || after.contains("usd") || after.contains("dollar");
        // "84k a month" with no currency: Filipino posts write pesos this way.
        let bare_monthly = thousands && (after.contains("month") || after.starts_with("/mo") || after.contains("buwan"));
        let php = before.contains('₱') || before.contains("php") || before.ends_with('p') || after.contains("php")
            || after.contains("peso") || bare_monthly;
        if (usd && value >= 1000.0) || (php && !usd && value >= 60_000.0) {
            // Include a directly attached currency marker in the highlight.
            let s = if before.ends_with('$') || before.ends_with('₱') || before.ends_with('p') {
                text[..s].char_indices().next_back().map_or(s, |(j, _)| j)
            } else {
                s
            };
            out.push((s, e));
        }
        i = e;
    }
    out
}

fn licenses(src: &str, n: &Norm) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in LICENSE_KEYS {
        for (_, e) in find_all(&n.text, key) {
            let rest = &n.text[e..];
            let skip = rest.len() - rest.trim_start_matches([' ', ':', '.', '#']).len();
            let start = e + skip;
            let len = n.text[start..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).unwrap_or(n.text.len() - start);
            if len >= 3 && n.text[start..start + len].chars().any(|c| c.is_ascii_digit()) {
                let id = n.hit(src, start, start + len).text.to_uppercase();
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
    out
}

/// Which signals fire in a post, before any weighting. This is the trainer's feature vector.
pub fn signals(input: &str) -> Vec<&'static str> {
    detect(input).0.iter().map(|f| f.id).collect()
}

pub fn analyze(input: &str) -> Report {
    let (mut findings, licenses, abroad) = detect(input);
    // A signal that training drove to zero is not evidence of anything, so it isn't shown.
    findings.retain(|f| f.weight > 0.0);
    findings.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    let z = bias() + findings.iter().map(|f| f.weight).sum::<f32>();
    // Capped at 99: a pattern match can never be certain.
    let score = if findings.is_empty() { 0 } else { (100.0 / (1.0 + (-z).exp())).round().min(99.0) as u8 };
    let level = match score {
        0..25 => "low",
        25..50 => "caution",
        50..75 => "high",
        _ => "severe",
    };
    Report { score, level, abroad, findings, licenses }
}

fn detect(input: &str) -> (Vec<Finding>, Vec<String>, bool) {
    let src = match input.char_indices().nth(MAX_CHARS) {
        Some((i, _)) => &input[..i],
        None => input,
    };
    let n = normalize(src);
    let to_hits = |ranges: Vec<(usize, usize)>| ranges.into_iter().map(|(s, e)| n.hit(src, s, e)).collect::<Vec<_>>();

    let mut findings: Vec<Finding> = RULES
        .iter()
        .filter_map(|r| {
            let mut ranges = match_terms(&n.text, r.terms);
            if r.id == "fees" {
                ranges.retain(|&(s, _)| !negated(&n.text, s));
            }
            let hits = to_hits(ranges);
            (!hits.is_empty()).then_some(Finding { id: r.id, title: r.title, why: r.why, weight: weight(r.id), hits })
        })
        .collect();

    let pay = high_pay(&n.text);
    if !pay.is_empty() {
        let no_exp = findings.iter().any(|f| f.id == "no_experience");
        findings.push(Finding {
            id: if no_exp { "too_good" } else { "high_pay" },
            title: if no_exp { "Too good to be true" } else { "Unusually high pay" },
            why: if no_exp {
                "High pay for work that needs no experience is the classic lure. Scam hubs advertise big salaries that victims never receive."
            } else {
                "High salaries are real for skilled jobs abroad, but they are also the main bait in fake offers. Check that the pay matches the job."
            },
            weight: weight(if no_exp { "too_good" } else { "high_pay" }),
            hits: to_hits(pay),
        });
    }

    let licenses = licenses(src, &n);
    let abroad = findings.iter().any(|f| matches!(f.id, "destination" | "conflict_zone" | "tourist_visa" | "bypass" | "backdoor_route"))
        || !match_terms(&n.text, ABROAD_TERMS).is_empty();
    if abroad && licenses.is_empty() {
        findings.push(Finding {
            id: "no_license",
            title: "No DMW license number",
            why: "Every agency allowed to recruit for jobs abroad has a DMW license number. An overseas offer without one is either direct hiring (which also needs DMW approval) or illegal recruitment.",
            weight: weight("no_license"),
            hits: Vec::new(),
        });
    }
    (findings, licenses, abroad)
}

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Report {
    pub fn to_json(&self) -> String {
        let mut o = String::with_capacity(4096);
        // Weights go out as integer tenths (2.5 -> 25) so the WASM build skips float formatting code.
        let tenths = |w: f32| (w * 10.0).round() as i32;
        o.push_str(&format!(
            "{{\"score\":{},\"level\":\"{}\",\"abroad\":{},\"bias\":{},\"findings\":[",
            self.score,
            self.level,
            self.abroad,
            tenths(bias())
        ));
        for (i, f) in self.findings.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push_str("{\"id\":");
            json_str(&mut o, f.id);
            o.push_str(",\"title\":");
            json_str(&mut o, f.title);
            o.push_str(",\"why\":");
            json_str(&mut o, f.why);
            o.push_str(",\"strength\":");
            json_str(&mut o, if f.weight >= 2.0 { "strong" } else if f.weight >= 1.0 { "medium" } else { "weak" });
            o.push_str(&format!(",\"weight\":{},\"hits\":[", tenths(f.weight)));
            for (j, h) in f.hits.iter().enumerate() {
                if j > 0 {
                    o.push(',');
                }
                o.push_str(&format!("{{\"start\":{},\"end\":{},\"text\":", h.start, h.end));
                json_str(&mut o, &h.text);
                o.push('}');
            }
            o.push_str("]}");
        }
        o.push_str("],\"licenses\":[");
        for (i, l) in self.licenses.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            json_str(&mut o, l);
        }
        o.push_str("]}");
        o
    }
}

/// Minimal C ABI for the browser, so no wasm-bindgen is needed.
/// JS: p = alloc(n); write UTF-8; r = analyze(p, n); read JSON at (r >> 32, r & 0xffffffff); free both.
#[cfg(target_arch = "wasm32")]
mod ffi {
    #[unsafe(no_mangle)]
    pub extern "C" fn alloc(len: usize) -> *mut u8 {
        Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
    }

    /// # Safety
    /// `ptr`/`len` must come from `alloc` or `analyze` and be freed once.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
    }

    /// # Safety
    /// `ptr`/`len` must describe a buffer returned by `alloc`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn analyze(ptr: *const u8, len: usize) -> u64 {
        let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
        let json = super::analyze(&String::from_utf8_lossy(bytes)).to_json().into_bytes().into_boxed_slice();
        let out_len = json.len() as u64;
        let out_ptr = Box::into_raw(json) as *mut u8 as usize as u64;
        (out_ptr << 32) | out_len
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(r: &Report) -> Vec<&str> {
        r.findings.iter().map(|f| f.id).collect()
    }

    #[test]
    fn scam_hub_offer_is_severe() {
        let r = analyze(
            "URGENT HIRING! Customer Service sa Cambodia, $1,500/month, kahit walang experience. \
             Tourist visa muna, may escort sa airport, no need OEC. Libre pamasahe! \
             Wag sabihin sa iba. PM me sa Telegram.",
        );
        assert_eq!((r.level, r.score), ("severe", 99));
        for id in ["tourist_visa", "bypass", "destination", "secrecy", "too_good", "no_license", "off_platform"] {
            assert!(ids(&r).contains(&id), "missing {id}: {:?}", ids(&r));
        }
    }

    #[test]
    fn licensed_agency_post_is_low() {
        let r = analyze(
            "ABC Manpower Services, DMW License No. DMW-123-LB-04152024-R. Hiring registered nurses for Saudi Arabia. \
             Requirements: BSN, PRC license, 2 years hospital experience. Apply at our office.",
        );
        assert_eq!(r.licenses, vec!["DMW-123-LB-04152024-R"]);
        assert_eq!(r.level, "low", "score {} {:?}", r.score, ids(&r));
    }

    #[test]
    fn new_signs_fire_on_recruiter_wording() {
        let r = analyze("Security guard sa Russia, $2,500/month + signing bonus. No agency, direct sa POEA. Kunwari turista lang.");
        for id in ["conflict_zone", "no_agency", "tourist_visa"] {
            assert!(ids(&r).contains(&id), "missing {id}: {:?}", ids(&r));
        }
        let r = analyze("POEA Job Hiring USA. Send payment to GCash. With or without license.");
        for id in ["impersonation", "fees", "no_experience"] {
            assert!(ids(&r).contains(&id), "missing {id}: {:?}", ids(&r));
        }
        // A real DMW announcement saying "no placement fee" must not count as a fee.
        for safe in ["No placement fee will be charged.", "ZERO PLACEMENT FEE", "Walang placement fee o processing fee."] {
            assert!(!ids(&analyze(safe)).contains(&"fees"), "{safe}");
        }
        for scam in ["They charged a P20,000 placement fee.", "Pay the processing fees via GCash", "P110,000 professional fee"] {
            assert!(ids(&analyze(scam)).contains(&"fees"), "{scam}");
        }
    }

    #[test]
    fn empty_input_scores_zero() {
        let r = analyze("");
        assert_eq!((r.score, r.level, r.findings.len()), (0, "low", 0));
    }

    #[test]
    fn whole_words_only() {
        // "laos" must not match inside another word; "secret" isn't a term but "secretary" shouldn't trip anything.
        let r = analyze("Secretary needed in Pilaosan office");
        assert!(r.findings.is_empty(), "{:?}", ids(&r));
    }

    #[test]
    fn offsets_are_utf16_and_survive_whitespace_and_emoji() {
        let text = "🔥🔥 Trabaho sa  MYANMAR\n\nagad";
        let r = analyze(text);
        let hit = &r.findings.iter().find(|f| f.id == "destination").unwrap().hits[0];
        let utf16: Vec<u16> = text.encode_utf16().collect();
        assert_eq!(String::from_utf16(&utf16[hit.start as usize..hit.end as usize]).unwrap(), "MYANMAR");
        assert_eq!(hit.text, "MYANMAR");
    }

    #[test]
    fn phrase_matches_across_line_breaks_and_curly_quotes() {
        let r = analyze("Please don\u{2019}t\ntell your family. Tourist\n  visa only.");
        assert!(ids(&r).contains(&"secrecy") && ids(&r).contains(&"tourist_visa"), "{:?}", ids(&r));
    }

    #[test]
    fn pay_parsing() {
        assert_eq!(high_pay("salary $1,200 monthly").len(), 1);
        assert_eq!(high_pay("sahod p80k").len(), 1);
        assert_eq!(high_pay("₱75,000 per month").len(), 1);
        assert_eq!(high_pay("80,000 php").len(), 1);
        assert!(high_pay("₱18,000 per month").is_empty());
        assert_eq!(high_pay("83-84k a month!").len(), 1);
        assert!(high_pay("need 50k followers").is_empty());
        assert!(high_pay("call 0917 123 4567").is_empty());
    }

    #[test]
    fn json_escapes_user_text() {
        let r = analyze("\"Cambodia\" \\ test");
        let json = r.to_json();
        assert!(json.contains(r#""text":"Cambodia""#), "{json}");
        let tenths = |w: f32| (w * 10.0).round() as i32;
        assert!(json.contains(&format!("\"bias\":{}", tenths(bias()))), "{json}");
        assert!(json.contains(&format!("\"weight\":{}", tenths(weight("destination")))), "{json}");
        assert!(json.starts_with('{') && json.ends_with('}'));
    }

    #[test]
    fn every_signal_has_a_prior_and_signals_match_findings() {
        let ids = signal_ids();
        assert_eq!(ids.len(), RULES.len() + COMPUTED.len());
        assert!(ids.iter().all(|id| prior(id) > 0.0));
        let text = "Tourist visa, Cambodia, $1,500, no experience";
        let found: Vec<_> = analyze(text).findings.iter().map(|f| f.id).collect();
        assert!(signals(text).iter().all(|id| found.contains(id) || weight(id) <= 0.0));
    }

    #[test]
    fn input_is_capped() {
        let long = "a ".repeat(MAX_CHARS) + "cambodia";
        assert!(analyze(&long).findings.is_empty());
    }
}
