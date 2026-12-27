use emojis::{Group, SkinTone};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmojiCategory {
    All,
    SmileysAndEmotion,
    PeopleAndBody,
    AnimalsAndNature,
    FoodAndDrink,
    TravelAndPlaces,
    Activities,
    Objects,
    Symbols,
    Flags,
}

impl EmojiCategory {
    pub fn from_key(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "smileys" | "smileys_and_emotion" => EmojiCategory::SmileysAndEmotion,
            "people" | "people_and_body" => EmojiCategory::PeopleAndBody,
            "animals" | "animals_and_nature" => EmojiCategory::AnimalsAndNature,
            "food" | "food_and_drink" => EmojiCategory::FoodAndDrink,
            "travel" | "travel_and_places" => EmojiCategory::TravelAndPlaces,
            "activities" => EmojiCategory::Activities,
            "objects" => EmojiCategory::Objects,
            "symbols" => EmojiCategory::Symbols,
            "flags" => EmojiCategory::Flags,
            _ => EmojiCategory::All,
        }
    }
    pub const TABS: &'static [(EmojiCategory, &'static str, &'static str)] = &[
        (EmojiCategory::SmileysAndEmotion, "😀", "Smileys & emotion"),
        (EmojiCategory::PeopleAndBody, "👋", "People"),
        (EmojiCategory::AnimalsAndNature, "🐻", "Animals & nature"),
        (EmojiCategory::FoodAndDrink, "🍔", "Food & drink"),
        (EmojiCategory::TravelAndPlaces, "🚗", "Travel & places"),
        (EmojiCategory::Activities, "⚽", "Activities"),
        (EmojiCategory::Objects, "💡", "Objects"),
        (EmojiCategory::Symbols, "❤️", "Symbols"),
        (EmojiCategory::Flags, "🏁", "Flags"),
    ];

    fn to_group(self) -> Option<Group> {
        match self {
            EmojiCategory::All => None,
            EmojiCategory::SmileysAndEmotion => Some(Group::SmileysAndEmotion),
            EmojiCategory::PeopleAndBody => Some(Group::PeopleAndBody),
            EmojiCategory::AnimalsAndNature => Some(Group::AnimalsAndNature),
            EmojiCategory::FoodAndDrink => Some(Group::FoodAndDrink),
            EmojiCategory::TravelAndPlaces => Some(Group::TravelAndPlaces),
            EmojiCategory::Activities => Some(Group::Activities),
            EmojiCategory::Objects => Some(Group::Objects),
            EmojiCategory::Symbols => Some(Group::Symbols),
            EmojiCategory::Flags => Some(Group::Flags),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EmojiEntry {
    pub glyph: String,
    pub name: &'static str,
}

pub fn skin_tone_from_index(idx: u8) -> Option<SkinTone> {
    match idx {
        1 => Some(SkinTone::Light),
        2 => Some(SkinTone::MediumLight),
        3 => Some(SkinTone::Medium),
        4 => Some(SkinTone::MediumDark),
        5 => Some(SkinTone::Dark),
        _ => None,
    }
}

pub const SKIN_TONE_SWATCHES: &[(u8, &str, &str)] = &[
    (0, "✋", "Default"),
    (1, "✋🏻", "Light"),
    (2, "✋🏼", "Medium-Light"),
    (3, "✋🏽", "Medium"),
    (4, "✋🏾", "Medium-Dark"),
    (5, "✋🏿", "Dark"),
];

pub fn list_emojis(category: EmojiCategory, query: &str, skin_tone_idx: u8) -> Vec<EmojiEntry> {
    let q = query.trim().to_ascii_lowercase();
    let tone = skin_tone_from_index(skin_tone_idx);

    let iter: Box<dyn Iterator<Item = &'static emojis::Emoji>> = if !q.is_empty() {
        Box::new(emojis::iter())
    } else if let Some(group) = category.to_group() {
        Box::new(group.emojis())
    } else {
        Box::new(emojis::iter())
    };

    let mut out = Vec::new();
    for e in iter {
        if !q.is_empty() {
            let name_match = e.name().to_ascii_lowercase().contains(&q);
            let shortcode_match = e
                .shortcodes()
                .any(|sc| sc.to_ascii_lowercase().contains(&q));
            if !name_match && !shortcode_match {
                continue;
            }
        }

        let glyph = if let Some(st) = tone {
            e.with_skin_tone(st)
                .map(|toned| toned.as_str().to_string())
                .unwrap_or_else(|| e.as_str().to_string())
        } else {
            e.as_str().to_string()
        };

        out.push(EmojiEntry {
            glyph,
            name: e.name(),
        });
    }
    out
}
