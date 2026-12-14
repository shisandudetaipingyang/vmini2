pub struct PinyinEntry {
    pub pinyin: &'static str,
    pub candidates: &'static [&'static str],
}

static C_BU: &[&str] = &["不", "部", "步"];
static C_DA: &[&str] = &["大", "打", "答"];
static C_DE: &[&str] = &["的", "得", "德"];
static C_DU: &[&str] = &["读", "度", "都"];
static C_DUSHU: &[&str] = &["读书"];
static C_FA: &[&str] = &["发", "法", "查"];
static C_HAO: &[&str] = &["好", "号", "浩"];
static C_HUA: &[&str] = &["话", "花", "化"];
static C_JI: &[&str] = &["机", "几", "及"];
static C_KAN: &[&str] = &["看", "刊"];
static C_LI: &[&str] = &["里", "理", "力"];
static C_MING: &[&str] = &["明", "名", "命"];
static C_NI: &[&str] = &["你", "尼"];
static C_PING: &[&str] = &["平", "评", "屏"];
static C_REN: &[&str] = &["人", "任", "认"];
static C_SAN: &[&str] = &["三", "散"];
static C_SANTI: &[&str] = &["三体"];
static C_SHI: &[&str] = &["是", "时", "事"];
static C_SHU: &[&str] = &["书", "数", "输"];
static C_SI: &[&str] = &["四", "思", "司"];
static C_SOU: &[&str] = &["搜"];
static C_SOUSUO: &[&str] = &["搜索"];
static C_TA: &[&str] = &["他", "她", "它"];
static C_TI: &[&str] = &["体", "题", "提"];
static C_WEI: &[&str] = &["为", "位", "未"];
static C_WEIXIN: &[&str] = &["微信"];
static C_WEN: &[&str] = &["文", "问", "闻"];
static C_WO: &[&str] = &["我"];
static C_XI: &[&str] = &["西", "希", "细"];
static C_XIAN: &[&str] = &["先", "现", "线"];
static C_XIANG: &[&str] = &["想", "向", "象"];
static C_XIANGFA: &[&str] = &["想法"];
static C_XIE: &[&str] = &["些", "写", "谢"];
static C_XIN: &[&str] = &["新", "心", "信"];
static C_XUE: &[&str] = &["学", "雪"];
static C_YI: &[&str] = &["一", "以", "已"];
static C_YOU: &[&str] = &["有", "又", "由"];
static C_ZHE: &[&str] = &["这", "着", "者"];
static C_ZHONG: &[&str] = &["中", "重", "种"];
static C_ZUO: &[&str] = &["做", "作", "坐"];

pub static LEXICON: &[PinyinEntry] = &[
    PinyinEntry { pinyin: "bu", candidates: C_BU },
    PinyinEntry { pinyin: "da", candidates: C_DA },
    PinyinEntry { pinyin: "de", candidates: C_DE },
    PinyinEntry { pinyin: "du", candidates: C_DU },
    PinyinEntry { pinyin: "dushu", candidates: C_DUSHU },
    PinyinEntry { pinyin: "fa", candidates: C_FA },
    PinyinEntry { pinyin: "hao", candidates: C_HAO },
    PinyinEntry { pinyin: "hua", candidates: C_HUA },
    PinyinEntry { pinyin: "ji", candidates: C_JI },
    PinyinEntry { pinyin: "kan", candidates: C_KAN },
    PinyinEntry { pinyin: "li", candidates: C_LI },
    PinyinEntry { pinyin: "ming", candidates: C_MING },
    PinyinEntry { pinyin: "ni", candidates: C_NI },
    PinyinEntry { pinyin: "ping", candidates: C_PING },
    PinyinEntry { pinyin: "ren", candidates: C_REN },
    PinyinEntry { pinyin: "san", candidates: C_SAN },
    PinyinEntry { pinyin: "santi", candidates: C_SANTI },
    PinyinEntry { pinyin: "shi", candidates: C_SHI },
    PinyinEntry { pinyin: "shu", candidates: C_SHU },
    PinyinEntry { pinyin: "si", candidates: C_SI },
    PinyinEntry { pinyin: "sou", candidates: C_SOU },
    PinyinEntry { pinyin: "sousuo", candidates: C_SOUSUO },
    PinyinEntry { pinyin: "ta", candidates: C_TA },
    PinyinEntry { pinyin: "ti", candidates: C_TI },
    PinyinEntry { pinyin: "wei", candidates: C_WEI },
    PinyinEntry { pinyin: "weixin", candidates: C_WEIXIN },
    PinyinEntry { pinyin: "wen", candidates: C_WEN },
    PinyinEntry { pinyin: "wo", candidates: C_WO },
    PinyinEntry { pinyin: "xi", candidates: C_XI },
    PinyinEntry { pinyin: "xian", candidates: C_XIAN },
    PinyinEntry { pinyin: "xiang", candidates: C_XIANG },
    PinyinEntry { pinyin: "xiangfa", candidates: C_XIANGFA },
    PinyinEntry { pinyin: "xie", candidates: C_XIE },
    PinyinEntry { pinyin: "xin", candidates: C_XIN },
    PinyinEntry { pinyin: "xue", candidates: C_XUE },
    PinyinEntry { pinyin: "yi", candidates: C_YI },
    PinyinEntry { pinyin: "you", candidates: C_YOU },
    PinyinEntry { pinyin: "zhe", candidates: C_ZHE },
    PinyinEntry { pinyin: "zhong", candidates: C_ZHONG },
    PinyinEntry { pinyin: "zuo", candidates: C_ZUO },
];

pub fn lookup_candidates(pinyin: &str, max_results: usize) -> Vec<&'static str> {
    if pinyin.is_empty() || max_results == 0 {
        return Vec::new();
    }
    let mut result = Vec::new();
    for exact in [true, false] {
        for entry in LEXICON {
            if (exact && entry.pinyin != pinyin)
                || (!exact && (entry.pinyin == pinyin || !entry.pinyin.starts_with(pinyin)))
            {
                continue;
            }
            for &candidate in entry.candidates {
                if !result.contains(&candidate) {
                    result.push(candidate);
                    if result.len() == max_results {
                        return result;
                    }
                }
            }
        }
    }
    result
}
