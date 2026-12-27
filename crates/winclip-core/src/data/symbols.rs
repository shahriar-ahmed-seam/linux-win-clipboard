use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolCategory {
    GeneralPunctuation,
    Currency,
    Latin,
    Geometric,
    Math,
    Supplemental,
}

impl SymbolCategory {
    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "general" | "punctuation" | "general_punctuation" => {
                Some(SymbolCategory::GeneralPunctuation)
            }
            "currency" => Some(SymbolCategory::Currency),
            "latin" => Some(SymbolCategory::Latin),
            "geometric" => Some(SymbolCategory::Geometric),
            "math" => Some(SymbolCategory::Math),
            "supplemental" => Some(SymbolCategory::Supplemental),
            _ => None,
        }
    }

    pub const TABS: &'static [(SymbolCategory, &'static str, &'static str)] = &[
        (SymbolCategory::GeneralPunctuation, "§", "General punctuation"),
        (SymbolCategory::Currency, "$", "Currency"),
        (SymbolCategory::Latin, "é", "Latin"),
        (SymbolCategory::Geometric, "◆", "Geometric"),
        (SymbolCategory::Math, "±", "Math"),
        (SymbolCategory::Supplemental, "⌘", "Supplemental"),
    ];
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct SymbolEntry {
    pub glyph: &'static str,
    pub name: &'static str,
    #[serde(skip)]
    pub category: SymbolCategory,
}

pub const SYMBOL_LIST: &[SymbolEntry] = &[
    // General punctuation
    SymbolEntry { glyph: "—", name: "em dash", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "–", name: "en dash", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "•", name: "bullet dot", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "·", name: "middle dot", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "…", name: "horizontal ellipsis dots", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "©", name: "copyright", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "®", name: "registered trademark", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "™", name: "trademark tm", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "§", name: "section sign", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "¶", name: "pilcrow paragraph", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "†", name: "dagger", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "‡", name: "double dagger", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "°", name: "degree", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "′", name: "prime feet minutes", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "″", name: "double prime inches seconds", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "‰", name: "per mille", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "№", name: "numero sign", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "¿", name: "inverted question mark", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "¡", name: "inverted exclamation mark", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "«", name: "left guillemet quote", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "»", name: "right guillemet quote", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "“", name: "left double quote", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "”", name: "right double quote", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "‘", name: "left single quote", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "’", name: "right single quote apostrophe", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "※", name: "reference mark", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "‽", name: "interrobang", category: SymbolCategory::GeneralPunctuation },
    SymbolEntry { glyph: "¦", name: "broken bar", category: SymbolCategory::GeneralPunctuation },

    // Currency
    SymbolEntry { glyph: "$", name: "dollar usd", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "€", name: "euro eur", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "£", name: "pound sterling gbp", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "¥", name: "yen yuan jpy cny", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "¢", name: "cent", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₹", name: "indian rupee inr", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "৳", name: "bengali taka bdt", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₩", name: "won krw", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₽", name: "ruble rub", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₺", name: "turkish lira try", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₱", name: "peso php", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "฿", name: "baht thb", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₫", name: "dong vnd", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₪", name: "shekel ils", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₴", name: "hryvnia uah", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₦", name: "naira ngn", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "₿", name: "bitcoin btc crypto", category: SymbolCategory::Currency },
    SymbolEntry { glyph: "¤", name: "generic currency", category: SymbolCategory::Currency },

    // Latin
    SymbolEntry { glyph: "á", name: "a acute", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "à", name: "a grave", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "â", name: "a circumflex", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ä", name: "a umlaut diaeresis", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ã", name: "a tilde", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "å", name: "a ring", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "æ", name: "ae ligature", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ç", name: "c cedilla", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "é", name: "e acute", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "è", name: "e grave", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ê", name: "e circumflex", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ë", name: "e umlaut", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "í", name: "i acute", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "î", name: "i circumflex", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ï", name: "i umlaut", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ñ", name: "n tilde", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ó", name: "o acute", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ô", name: "o circumflex", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ö", name: "o umlaut", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ø", name: "o stroke", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "œ", name: "oe ligature", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ß", name: "sharp s eszett", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ú", name: "u acute", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "û", name: "u circumflex", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ü", name: "u umlaut", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ÿ", name: "y umlaut", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "þ", name: "thorn", category: SymbolCategory::Latin },
    SymbolEntry { glyph: "ð", name: "eth", category: SymbolCategory::Latin },

    // Geometric & Arrows
    SymbolEntry { glyph: "→", name: "right arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "←", name: "left arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "↑", name: "up arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "↓", name: "down arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "↔", name: "left right arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "↕", name: "up down arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "↗", name: "north east arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "↘", name: "south east arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "⇒", name: "implies double right arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "⇐", name: "double left arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "⇔", name: "iff double arrow", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "■", name: "black square", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "□", name: "white square", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "●", name: "black circle", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "○", name: "white circle", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "◆", name: "black diamond", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "◇", name: "white diamond", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "▲", name: "up triangle", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "▼", name: "down triangle", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "▶", name: "right triangle play", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "◀", name: "left triangle", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "★", name: "black star", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "☆", name: "white star", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "✓", name: "check mark tick", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "✔", name: "heavy check mark", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "✗", name: "ballot x cross", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "✘", name: "heavy ballot x", category: SymbolCategory::Geometric },
    SymbolEntry { glyph: "❤", name: "heart", category: SymbolCategory::Geometric },

    // Math
    SymbolEntry { glyph: "±", name: "plus minus", category: SymbolCategory::Math },
    SymbolEntry { glyph: "×", name: "multiply times", category: SymbolCategory::Math },
    SymbolEntry { glyph: "÷", name: "divide division", category: SymbolCategory::Math },
    SymbolEntry { glyph: "≠", name: "not equal", category: SymbolCategory::Math },
    SymbolEntry { glyph: "≈", name: "approximately equal", category: SymbolCategory::Math },
    SymbolEntry { glyph: "≡", name: "identical congruent", category: SymbolCategory::Math },
    SymbolEntry { glyph: "≤", name: "less than or equal", category: SymbolCategory::Math },
    SymbolEntry { glyph: "≥", name: "greater than or equal", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∞", name: "infinity", category: SymbolCategory::Math },
    SymbolEntry { glyph: "√", name: "square root radical", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∑", name: "summation sigma", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∏", name: "product pi", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∫", name: "integral", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∂", name: "partial derivative", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∆", name: "increment delta", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∇", name: "nabla gradient", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∈", name: "element of in", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∉", name: "not element of", category: SymbolCategory::Math },
    SymbolEntry { glyph: "⊂", name: "subset of", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∪", name: "union", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∩", name: "intersection", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∀", name: "for all", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∃", name: "there exists", category: SymbolCategory::Math },
    SymbolEntry { glyph: "∅", name: "empty set null", category: SymbolCategory::Math },
    SymbolEntry { glyph: "π", name: "pi", category: SymbolCategory::Math },
    SymbolEntry { glyph: "θ", name: "theta", category: SymbolCategory::Math },
    SymbolEntry { glyph: "λ", name: "lambda", category: SymbolCategory::Math },
    SymbolEntry { glyph: "μ", name: "micro mu", category: SymbolCategory::Math },
    SymbolEntry { glyph: "σ", name: "sigma", category: SymbolCategory::Math },
    SymbolEntry { glyph: "Ω", name: "ohm omega", category: SymbolCategory::Math },
    SymbolEntry { glyph: "²", name: "superscript two squared", category: SymbolCategory::Math },
    SymbolEntry { glyph: "³", name: "superscript three cubed", category: SymbolCategory::Math },
    SymbolEntry { glyph: "½", name: "one half fraction", category: SymbolCategory::Math },
    SymbolEntry { glyph: "¼", name: "one quarter fraction", category: SymbolCategory::Math },
    SymbolEntry { glyph: "¾", name: "three quarters fraction", category: SymbolCategory::Math },

    // Supplemental
    SymbolEntry { glyph: "⌘", name: "command cmd key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⌥", name: "option alt key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⇧", name: "shift key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⌃", name: "control ctrl key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⌫", name: "backspace delete key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⏎", name: "return enter key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⇥", name: "tab key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⎋", name: "escape esc key", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "␣", name: "space bar", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "☎", name: "telephone phone", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "✉", name: "envelope mail email", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "✂", name: "scissors cut", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⚡", name: "lightning high voltage", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "☀", name: "sun sunny", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "☁", name: "cloud", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "☂", name: "umbrella", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "❄", name: "snowflake", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♪", name: "eighth note music", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♫", name: "beamed eighth notes music", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♠", name: "spade card", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♣", name: "club card", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♥", name: "heart card", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♦", name: "diamond card", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⚠", name: "warning caution", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "♻", name: "recycle", category: SymbolCategory::Supplemental },
    SymbolEntry { glyph: "⚙", name: "gear settings", category: SymbolCategory::Supplemental },
];

pub fn list_symbols(category: Option<SymbolCategory>, query: &str) -> Vec<&'static SymbolEntry> {
    let q = query.trim().to_ascii_lowercase();
    SYMBOL_LIST
        .iter()
        .filter(|s| {
            if !q.is_empty() {
                s.name.contains(&q) || s.glyph.to_ascii_lowercase().contains(&q)
            } else if let Some(cat) = category {
                s.category == cat
            } else {
                true
            }
        })
        .collect()
}
