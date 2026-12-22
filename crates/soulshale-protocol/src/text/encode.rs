//! Encoding of components to NBT and JSON.

use super::{
    Arg, ClickEvent, Component, Content, DEFAULT_ATLAS, HoverEvent, NbtSource, ObjectInfo, Style,
    java_double, java_float,
};
use serde_json::{Map, Number, Value};
use soulshale_nbt::{Compound, List, Tag};

pub(super) fn bool_tag(v: bool) -> Tag {
    Tag::Byte(i8::from(v))
}

fn opt_component_nbt(c: &mut Compound, name: &str, v: Option<&Component>) {
    if let Some(v) = v {
        c.insert(name, v.to_nbt());
    }
}

pub(super) fn content_to_nbt(content: &Content, c: &mut Compound) {
    match content {
        Content::Text(t) => c.insert("text", t.as_str()),
        Content::Translatable {
            key,
            fallback,
            args,
        } => {
            c.insert("translate", key.as_str());
            if let Some(f) = fallback {
                c.insert("fallback", f.as_str());
            }
            if !args.is_empty() {
                c.insert("with", args_to_nbt(args));
            }
        }
        Content::Score { name, objective } => {
            let inner = Compound::new()
                .with("name", name.as_str())
                .with("objective", objective.as_str())
                .in_java_hash_order();
            c.insert("score", inner);
        }
        Content::Selector { pattern, separator } => {
            c.insert("selector", pattern.as_str());
            opt_component_nbt(c, "separator", separator.as_deref());
        }
        Content::Keybind(k) => c.insert("keybind", k.as_str()),
        Content::Nbt {
            path,
            interpret,
            separator,
            source,
            ..
        } => {
            c.insert("nbt", path.as_str());
            if *interpret {
                c.insert("interpret", bool_tag(true));
            }
            opt_component_nbt(c, "separator", separator.as_deref());
            match source {
                NbtSource::Entity(s) => c.insert("entity", s.as_str()),
                NbtSource::Block(s) => c.insert("block", s.as_str()),
                NbtSource::Storage(s) => c.insert("storage", s.as_str()),
            }
        }
        Content::Object { info, fallback } => {
            match info {
                ObjectInfo::Atlas { atlas, sprite } => {
                    if atlas != DEFAULT_ATLAS {
                        c.insert("atlas", atlas.as_str());
                    }
                    c.insert("sprite", sprite.as_str());
                }
                ObjectInfo::Player { player, hat } => {
                    c.insert("player", player.0.clone());
                    if !*hat {
                        c.insert("hat", bool_tag(false));
                    }
                }
            }
            opt_component_nbt(c, "fallback", fallback.as_deref());
        }
    }
}

/// `NbtOps.createList` for the `with` list: homogeneous byte/int/long lists become arrays;
/// other lists keep their tags and the NBT writer wraps mixed-type elements in `{"": value}`.
fn args_to_nbt(args: &[Arg]) -> Tag {
    let tags: Vec<Tag> = args.iter().map(arg_to_nbt).collect();
    let same_type = tags.windows(2).all(|w| match (w.first(), w.get(1)) {
        (Some(a), Some(b)) => std::mem::discriminant(a) == std::mem::discriminant(b),
        _ => true,
    });
    if same_type {
        match tags.first() {
            Some(Tag::Byte(_)) => {
                let v = tags
                    .iter()
                    .map(|t| match t {
                        Tag::Byte(b) => *b,
                        _ => 0,
                    })
                    .collect();
                return Tag::ByteArray(v);
            }
            Some(Tag::Int(_)) => {
                let v = tags
                    .iter()
                    .map(|t| match t {
                        Tag::Int(i) => *i,
                        _ => 0,
                    })
                    .collect();
                return Tag::IntArray(v);
            }
            Some(Tag::Long(_)) => {
                let v = tags
                    .iter()
                    .map(|t| match t {
                        Tag::Long(l) => *l,
                        _ => 0,
                    })
                    .collect();
                return Tag::LongArray(v);
            }
            _ => {}
        }
    }
    Tag::List(List(tags))
}

fn arg_to_nbt(arg: &Arg) -> Tag {
    match arg {
        Arg::Component(c) => c.to_nbt(),
        Arg::String(s) => Tag::String(s.clone()),
        Arg::Byte(v) => Tag::Byte(*v),
        Arg::Short(v) => Tag::Short(*v),
        Arg::Int(v) => Tag::Int(*v),
        Arg::Long(v) => Tag::Long(*v),
        Arg::Float(v) => Tag::Float(*v),
        Arg::Double(v) => Tag::Double(*v),
        Arg::Bool(v) => bool_tag(*v),
    }
}

pub(super) fn style_to_nbt(s: &Style, c: &mut Compound) {
    if let Some(color) = s.color {
        c.insert("color", color.serialize());
    }
    for (name, v) in [
        ("bold", s.bold),
        ("italic", s.italic),
        ("underlined", s.underlined),
        ("strikethrough", s.strikethrough),
        ("obfuscated", s.obfuscated),
    ] {
        if let Some(v) = v {
            c.insert(name, bool_tag(v));
        }
    }
    if let Some(e) = &s.click_event {
        c.insert("clickEvent", click_to_nbt(e));
    }
    if let Some(e) = &s.hover_event {
        c.insert("hoverEvent", hover_to_nbt(e));
    }
    if let Some(i) = &s.insertion {
        c.insert("insertion", i.as_str());
    }
    if let Some(f) = &s.font {
        c.insert("font", f.as_str());
    }
}

/// 1.21.1 `ClickEvent.CODEC`: `{action, value}` (value is always a string).
fn click_to_nbt(e: &ClickEvent) -> Tag {
    let mut c = Compound::new();
    let value = match e {
        ClickEvent::OpenUrl(v)
        | ClickEvent::RunCommand(v)
        | ClickEvent::SuggestCommand(v)
        | ClickEvent::CopyToClipboard(v) => v.clone(),
        ClickEvent::ChangePage(p) => p.to_string(),
    };
    c.insert("value", value);
    c.insert("action", e.action());
    Tag::Compound(c.in_java_hash_order())
}

/// 1.21.1 `HoverEvent.CODEC`: `{action, contents}`.
fn hover_to_nbt(e: &HoverEvent) -> Tag {
    let mut c = Compound::new();
    match e {
        HoverEvent::ShowText(t) => c.insert("contents", t.to_nbt()),
        HoverEvent::ShowItem {
            id,
            count,
            components,
        } => {
            let mut item = Compound::new();
            item.insert("id", id.as_str());
            item.insert("count", Tag::Int(*count));
            if let Some(p) = components {
                item.insert("components", p.0.clone());
            }
            c.insert("contents", Tag::Compound(item.in_java_hash_order()));
        }
        HoverEvent::ShowEntity { id, uuid, name } => {
            let mut entity = Compound::new();
            entity.insert("type", id.as_str());
            entity.insert("id", Tag::uuid(*uuid));
            if let Some(n) = name {
                entity.insert("name", n.to_nbt());
            }
            c.insert("contents", Tag::Compound(entity.in_java_hash_order()));
        }
    }
    c.insert("action", e.action());
    Tag::Compound(c.in_java_hash_order())
}

// ---------------------------------------------------------------------------------------------
// JSON encoding in codec order.

/// An ordered JSON tree (Gson keeps insertion order; `serde_json` maps here do not).
pub(super) enum Json {
    Scalar(Value),
    /// A float or double as Gson writes it (`Float.toString`, `Double.toString`).
    Decimal(String),
    Array(Vec<Json>),
    Object(Vec<(&'static str, Json)>),
    /// An object with owned keys (opaque NBT compounds).
    OwnedObject(Vec<(String, Json)>),
}

impl Json {
    fn str(s: &str) -> Self {
        Self::Scalar(Value::String(s.to_owned()))
    }

    pub(super) fn write(&self, out: &mut String) {
        match self {
            Self::Scalar(v) => out.push_str(&v.to_string()),
            Self::Decimal(v) => out.push_str(v),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Self::Object(fields) => {
                out.push('{');
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&Value::String((*k).to_owned()).to_string());
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
            Self::OwnedObject(fields) => {
                out.push('{');
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&Value::String(k.clone()).to_string());
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

pub(super) fn json_value(j: &Json) -> Value {
    match j {
        Json::Scalar(v) => v.clone(),
        Json::Decimal(v) => serde_json::from_str(v).unwrap_or(Value::Null),
        Json::Array(items) => Value::Array(items.iter().map(json_value).collect()),
        Json::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| ((*k).to_owned(), json_value(v)))
                .collect::<Map<String, Value>>(),
        ),
        Json::OwnedObject(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), json_value(v)))
                .collect::<Map<String, Value>>(),
        ),
    }
}

/// A finite float in Java's form; others are `null` like `serde_json` writes them.
fn json_decimal(text: String, finite: bool) -> Json {
    if finite {
        Json::Decimal(text)
    } else {
        Json::Scalar(Value::Null)
    }
}

/// `NbtOps` → `JsonOps` conversion of opaque data.
fn tag_to_json(tag: &Tag) -> Json {
    let num = |n: Number| Json::Scalar(Value::Number(n));
    match tag {
        Tag::Byte(v) => num(Number::from(*v)),
        Tag::Short(v) => num(Number::from(*v)),
        Tag::Int(v) => num(Number::from(*v)),
        Tag::Long(v) => num(Number::from(*v)),
        Tag::Float(v) => json_decimal(java_float(*v), v.is_finite()),
        Tag::Double(v) => json_decimal(java_double(*v), v.is_finite()),
        Tag::String(s) => Json::str(s),
        Tag::ByteArray(a) => Json::Array(a.iter().map(|v| num(Number::from(*v))).collect()),
        Tag::IntArray(a) => Json::Array(a.iter().map(|v| num(Number::from(*v))).collect()),
        Tag::LongArray(a) => Json::Array(a.iter().map(|v| num(Number::from(*v))).collect()),
        Tag::List(l) => Json::Array(l.0.iter().map(tag_to_json).collect()),
        Tag::Compound(c) => Json::OwnedObject(
            c.iter()
                .map(|(k, v)| (k.to_owned(), tag_to_json(v)))
                .collect(),
        ),
    }
}

impl Component {
    pub(super) fn to_json_tree(&self) -> Json {
        if let Some(t) = self.collapsed() {
            return Json::str(t);
        }
        let mut f: Vec<(&'static str, Json)> = Vec::new();
        content_to_json(&self.content, &mut f);
        if !self.extra.is_empty() {
            f.push((
                "extra",
                Json::Array(self.extra.iter().map(Self::to_json_tree).collect()),
            ));
        }
        style_to_json(&self.style, &mut f);
        Json::Object(f)
    }
}

fn content_to_json(content: &Content, f: &mut Vec<(&'static str, Json)>) {
    let opt = |f: &mut Vec<(&'static str, Json)>, name, v: &Option<Box<Component>>| {
        if let Some(v) = v {
            f.push((name, v.to_json_tree()));
        }
    };
    match content {
        Content::Text(t) => f.push(("text", Json::str(t))),
        Content::Translatable {
            key,
            fallback,
            args,
        } => {
            f.push(("translate", Json::str(key)));
            if let Some(fb) = fallback {
                f.push(("fallback", Json::str(fb)));
            }
            if !args.is_empty() {
                f.push(("with", Json::Array(args.iter().map(arg_to_json).collect())));
            }
        }
        Content::Score { name, objective } => f.push((
            "score",
            Json::Object(vec![
                ("name", Json::str(name)),
                ("objective", Json::str(objective)),
            ]),
        )),
        Content::Selector { pattern, separator } => {
            f.push(("selector", Json::str(pattern)));
            opt(f, "separator", separator);
        }
        Content::Keybind(k) => f.push(("keybind", Json::str(k))),
        Content::Nbt {
            path,
            interpret,
            separator,
            source,
            ..
        } => {
            f.push(("nbt", Json::str(path)));
            if *interpret {
                f.push(("interpret", Json::Scalar(Value::Bool(true))));
            }
            opt(f, "separator", separator);
            match source {
                NbtSource::Entity(s) => f.push(("entity", Json::str(s))),
                NbtSource::Block(s) => f.push(("block", Json::str(s))),
                NbtSource::Storage(s) => f.push(("storage", Json::str(s))),
            }
        }
        Content::Object { info, fallback } => {
            match info {
                ObjectInfo::Atlas { atlas, sprite } => {
                    if atlas != DEFAULT_ATLAS {
                        f.push(("atlas", Json::str(atlas)));
                    }
                    f.push(("sprite", Json::str(sprite)));
                }
                ObjectInfo::Player { player, hat } => {
                    f.push(("player", tag_to_json(&player.0)));
                    if !*hat {
                        f.push(("hat", Json::Scalar(Value::Bool(false))));
                    }
                }
            }
            opt(f, "fallback", fallback);
        }
    }
}

fn arg_to_json(arg: &Arg) -> Json {
    let num = |n: Number| Json::Scalar(Value::Number(n));
    match arg {
        Arg::Component(c) => c.to_json_tree(),
        Arg::String(s) => Json::str(s),
        Arg::Byte(v) => num(Number::from(*v)),
        Arg::Short(v) => num(Number::from(*v)),
        Arg::Int(v) => num(Number::from(*v)),
        Arg::Long(v) => num(Number::from(*v)),
        Arg::Float(v) => json_decimal(java_float(*v), v.is_finite()),
        Arg::Double(v) => json_decimal(java_double(*v), v.is_finite()),
        Arg::Bool(v) => Json::Scalar(Value::Bool(*v)),
    }
}

fn style_to_json(s: &Style, f: &mut Vec<(&'static str, Json)>) {
    if let Some(color) = s.color {
        f.push(("color", Json::str(&color.serialize())));
    }
    for (name, v) in [
        ("bold", s.bold),
        ("italic", s.italic),
        ("underlined", s.underlined),
        ("strikethrough", s.strikethrough),
        ("obfuscated", s.obfuscated),
    ] {
        if let Some(v) = v {
            f.push((name, Json::Scalar(Value::Bool(v))));
        }
    }
    if let Some(e) = &s.click_event {
        let value = match e {
            ClickEvent::OpenUrl(v)
            | ClickEvent::RunCommand(v)
            | ClickEvent::SuggestCommand(v)
            | ClickEvent::CopyToClipboard(v) => v.clone(),
            ClickEvent::ChangePage(p) => p.to_string(),
        };
        f.push((
            "clickEvent",
            Json::Object(vec![
                ("action", Json::str(e.action())),
                ("value", Json::str(&value)),
            ]),
        ));
    }
    if let Some(e) = &s.hover_event {
        let (contents, action) = match e.as_ref() {
            HoverEvent::ShowText(t) => (t.to_json_tree(), e.action()),
            HoverEvent::ShowItem {
                id,
                count,
                components,
            } => {
                let mut c: Vec<(&'static str, Json)> = vec![
                    ("id", Json::str(id)),
                    ("count", Json::Scalar(Value::Number(Number::from(*count)))),
                ];
                if let Some(p) = components {
                    c.push(("components", tag_to_json(&p.0)));
                }
                (Json::Object(c), e.action())
            }
            HoverEvent::ShowEntity { id, uuid, name } => {
                let ints = soulshale_nbt::snbt::uuid_to_ints(*uuid);
                let mut c: Vec<(&'static str, Json)> = vec![
                    ("type", Json::str(id)),
                    (
                        "id",
                        Json::Array(
                            ints.iter()
                                .map(|v| Json::Scalar(Value::Number(Number::from(*v))))
                                .collect(),
                        ),
                    ),
                ];
                if let Some(n) = name {
                    c.push(("name", n.to_json_tree()));
                }
                (Json::Object(c), e.action())
            }
        };
        f.push((
            "hoverEvent",
            Json::Object(vec![
                ("contents", contents),
                ("action", Json::str(action)),
            ]),
        ));
    }
    if let Some(i) = &s.insertion {
        f.push(("insertion", Json::str(i)));
    }
    if let Some(font) = &s.font {
        f.push(("font", Json::str(font)));
    }
}

// ---------------------------------------------------------------------------------------------
// Decoding: one decoder over NBT and JSON input through a small view trait.
