use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KaomojiCategory {
    Classic,
    Happy,
    Greeting,
    ActingCute,
    Sad,
    Angry,
    Love,
    Animals,
}

impl KaomojiCategory {
    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "classic" => Some(KaomojiCategory::Classic),
            "happy" => Some(KaomojiCategory::Happy),
            "greeting" => Some(KaomojiCategory::Greeting),
            "cute" | "acting_cute" => Some(KaomojiCategory::ActingCute),
            "sad" => Some(KaomojiCategory::Sad),
            "angry" => Some(KaomojiCategory::Angry),
            "love" => Some(KaomojiCategory::Love),
            "animals" => Some(KaomojiCategory::Animals),
            _ => None,
        }
    }

    pub const TABS: &'static [(KaomojiCategory, &'static str, &'static str)] = &[
        (KaomojiCategory::Classic, ":-)", "Classic"),
        (KaomojiCategory::Happy, "^_^", "Happy"),
        (KaomojiCategory::Greeting, "o/", "Greeting"),
        (KaomojiCategory::ActingCute, "UwU", "Acting cute"),
        (KaomojiCategory::Sad, "T_T", "Sad"),
        (KaomojiCategory::Angry, ">_<", "Angry"),
        (KaomojiCategory::Love, "♥", "Love"),
        (KaomojiCategory::Animals, "ʕ•ᴥ•ʔ", "Animals"),
    ];
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct KaomojiEntry {
    pub text: &'static str,
    pub keywords: &'static str,
    #[serde(skip)]
    pub category: KaomojiCategory,
}

pub const KAOMOJI_LIST: &[KaomojiEntry] = &[
    // Classic
    KaomojiEntry { text: "¯\\_(ツ)_/¯", keywords: "shrug idk dunno classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(╯°□°)╯︵ ┻━┻", keywords: "table flip angry rage classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "┬─┬ノ( º _ ºノ)", keywords: "table put back calm classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "ಠ_ಠ", keywords: "disapproval look stare classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "( ͡° ͜ʖ ͡°)", keywords: "lenny face smirk classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "༼ つ ◕_◕ ༽つ", keywords: "give take energy gib classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(⌐■_■)", keywords: "cool sunglasses deal with it classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(•_•) ( •_•)>⌐■-■ (⌐■_■)", keywords: "sunglasses cool csi classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "¯\\_( ͡° ͜ʖ ͡°)_/¯", keywords: "shrug lenny classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(-_-;)", keywords: "sweat awkward classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(¬_¬)", keywords: "side eye unimpressed classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(°_°)", keywords: "blank surprised classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "o_O", keywords: "confused eyebrow classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "¯\\(°_o)/¯", keywords: "confused shrug classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(☞ﾟヮﾟ)☞", keywords: "point finger guns classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "☜(ﾟヮﾟ☜)", keywords: "point left finger guns classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "(づ｡◕‿‿◕｡)づ", keywords: "hug reach classic", category: KaomojiCategory::Classic },
    KaomojiEntry { text: "ヾ(⌐■_■)ノ♪", keywords: "dance music cool classic", category: KaomojiCategory::Classic },

    // Happy
    KaomojiEntry { text: "(^_^)", keywords: "happy smile joy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(ﾉ◕ヮ◕)ﾉ*:･ﾟ✧", keywords: "sparkle magic excited happy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "ヽ(^o^)ノ", keywords: "cheer celebrate yay happy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "＼(^o^)／", keywords: "yay hooray happy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(≧▽≦)", keywords: "laughing super happy joy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(*^▽^*)", keywords: "happy smile blush", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(o^▽^o)", keywords: "smile happy cheerful", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(´∀`)", keywords: "gentle smile happy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(⌒▽⌒)☆", keywords: "star happy grin", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "٩(◕‿◕｡)۶", keywords: "yay excited arms up happy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(☆▽☆)", keywords: "starry eyes amazed happy", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "╰(*°▽°*)╯", keywords: "excited happy cheer", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "(●'◡'●)", keywords: "smile happy cute", category: KaomojiCategory::Happy },
    KaomojiEntry { text: "♪(´▽｀)", keywords: "singing music happy", category: KaomojiCategory::Happy },

    // Greeting
    KaomojiEntry { text: "(・∀・)ノ", keywords: "hello hi wave greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "(^-^)/", keywords: "hi bye wave greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "(´・ω・)ﾉ", keywords: "hello wave greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "ヾ(＾-＾)ノ", keywords: "wave hello greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "o/", keywords: "hi wave greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "\\o/", keywords: "cheer greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "( ^_^)／", keywords: "hi wave greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "(｡･ω･)ﾉﾞ", keywords: "hello cute wave greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "( ^_^)／＼(^_^ )", keywords: "high five greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "(´▽`)ﾉ", keywords: "bye hello greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "(*・ω・)ﾉ", keywords: "hi greeting", category: KaomojiCategory::Greeting },
    KaomojiEntry { text: "m(_ _)m", keywords: "bow sorry thank you greeting", category: KaomojiCategory::Greeting },

    // Acting cute
    KaomojiEntry { text: "(◕‿◕)", keywords: "cute innocent eyes", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(｡◕‿◕｡)", keywords: "cute blush smile", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(•ᴗ•)", keywords: "tiny smile cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(｡•̀ᴗ-)✧", keywords: "wink sparkle cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(≧◡≦)", keywords: "blush happy cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(*≧ω≦*)", keywords: "kawaii cute blush", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(´• ω •`)", keywords: "shy cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(⁄ ⁄•⁄ω⁄•⁄ ⁄)", keywords: "embarrassed blush shy cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(✿◠‿◠)", keywords: "flower cute smile", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(づ￣ ³￣)づ", keywords: "kiss hug cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "(っ´▽`)っ", keywords: "hug cute", category: KaomojiCategory::ActingCute },
    KaomojiEntry { text: "( •_•)>⌐■-■", keywords: "cool cute", category: KaomojiCategory::ActingCute },

    // Sad
    KaomojiEntry { text: "(T_T)", keywords: "cry crying sad tears", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(;_;)", keywords: "cry sad", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(╥_╥)", keywords: "sobbing crying sad", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(ಥ﹏ಥ)", keywords: "tears sad crying", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(╯︵╰,)", keywords: "sad disappointed frown", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(´;︵;`)", keywords: "cry sad pout", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(っ- ‸ – ς)", keywords: "tired sleepy sad", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(μ_μ)", keywords: "sad down", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(´･_･`)", keywords: "worried sad sorry", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(ノ_<。)", keywords: "ouch crying sad", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(-_-)", keywords: "tired sigh sad", category: KaomojiCategory::Sad },
    KaomojiEntry { text: "(︶︹︺)", keywords: "upset frown sad", category: KaomojiCategory::Sad },

    // Angry
    KaomojiEntry { text: "(╬ಠ益ಠ)", keywords: "furious mad angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(ノಠ益ಠ)ノ彡┻━┻", keywords: "rage flip table angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(ง'̀-'́)ง", keywords: "fight boxing angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(҂` ﾛ ´)凸", keywords: "mad angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(⇀‸↼‶)", keywords: "annoyed grumpy angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(눈_눈)", keywords: "glare annoyed angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(>_<)", keywords: "frustrated argh angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(`Д´)", keywords: "yell mad angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "o(>< )o", keywords: "tantrum angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(¬_¬\")", keywords: "annoyed sweat angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "(；￣Д￣)", keywords: "shocked annoyed angry", category: KaomojiCategory::Angry },
    KaomojiEntry { text: "┻━┻ ︵ヽ(`Д´)ﾉ︵ ┻━┻", keywords: "double table flip rage angry", category: KaomojiCategory::Angry },

    // Love
    KaomojiEntry { text: "(♡°▽°♡)", keywords: "love heart eyes", category: KaomojiCategory::Love },
    KaomojiEntry { text: "(´∀｀)♡", keywords: "love smile heart", category: KaomojiCategory::Love },
    KaomojiEntry { text: "(♥ω♥*)", keywords: "love heart cute", category: KaomojiCategory::Love },
    KaomojiEntry { text: "(◍•ᴗ•◍)❤", keywords: "love heart blush", category: KaomojiCategory::Love },
    KaomojiEntry { text: "( ˘ ³˘)♥", keywords: "kiss love heart", category: KaomojiCategory::Love },
    KaomojiEntry { text: "(*˘︶˘*).｡.:*♡", keywords: "peaceful love heart", category: KaomojiCategory::Love },
    KaomojiEntry { text: "(●´□`)♡", keywords: "adore love", category: KaomojiCategory::Love },
    KaomojiEntry { text: "♡( ◡‿◡ )", keywords: "bliss love", category: KaomojiCategory::Love },
    KaomojiEntry { text: "♥‿♥", keywords: "in love heart", category: KaomojiCategory::Love },
    KaomojiEntry { text: "(｡♥‿♥｡)", keywords: "love heart eyes", category: KaomojiCategory::Love },

    // Animals
    KaomojiEntry { text: "ʕ•ᴥ•ʔ", keywords: "bear animal cute", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "(=^･ω･^=)", keywords: "cat kitty meow animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "(=^･ｪ･^=)", keywords: "cat animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "(=^‥^=)", keywords: "cat animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "▽・ᴥ・▽", keywords: "dog puppy woof animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "(ᵔᴥᵔ)", keywords: "dog happy animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "／(•ㅅ•)＼", keywords: "rabbit bunny animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "(•ө•)♡", keywords: "bird chick animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "<コ:彡", keywords: "squid octopus animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "><(((*>", keywords: "fish animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "ʕノ•ᴥ•ʔノ ︵ ┻━┻", keywords: "bear flip table animal", category: KaomojiCategory::Animals },
    KaomojiEntry { text: "(V)(°,,,°)(V)", keywords: "crab zoidberg animal", category: KaomojiCategory::Animals },
];

pub fn list_kaomoji(category: Option<KaomojiCategory>, query: &str) -> Vec<&'static KaomojiEntry> {
    let q = query.trim().to_ascii_lowercase();
    KAOMOJI_LIST
        .iter()
        .filter(|k| {
            if !q.is_empty() {
                k.keywords.contains(&q) || k.text.to_ascii_lowercase().contains(&q)
            } else if let Some(cat) = category {
                k.category == cat
            } else {
                true
            }
        })
        .collect()
}
