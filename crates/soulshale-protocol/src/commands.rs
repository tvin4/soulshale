//! Wire form of the command tree (`ClientboundCommandsPacket`) and of argument parsers
//! (`ArgumentTypeInfos`).

use crate::codec::{Decode, DecodeLimited, Encode, Error, Reader, Result, write_len, write_varint};
use crate::types::Identifier;
use soulshale_data::names;
use soulshale_data::registry::{COMMAND_ARGUMENT_TYPE, Registry};

/// Node flags of the commands packet.
mod flag {
    pub const TYPE_MASK: u8 = 3;
    pub const LITERAL: u8 = 1;
    pub const ARGUMENT: u8 = 2;
    pub const EXECUTABLE: u8 = 4;
    pub const REDIRECT: u8 = 8;
    pub const CUSTOM_SUGGESTIONS: u8 = 16;
    pub const RESTRICTED: u8 = 32;
}

/// Brigadier's string argument kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StringKind {
    /// One word without spaces.
    SingleWord,
    /// A word or a quoted phrase.
    QuotablePhrase,
    /// The rest of the input.
    GreedyPhrase,
}

/// The properties an argument parser sends to the client.
#[derive(Debug, Clone, PartialEq)]
pub enum ParserProps {
    /// No properties.
    None,
    /// `brigadier:float` bounds.
    Float { min: Option<f32>, max: Option<f32> },
    /// `brigadier:double` bounds.
    Double { min: Option<f64>, max: Option<f64> },
    /// `brigadier:integer` bounds.
    Integer { min: Option<i32>, max: Option<i32> },
    /// `brigadier:long` bounds.
    Long { min: Option<i64>, max: Option<i64> },
    /// `brigadier:string`: the argument's kind, sent as one properties byte (0, 1, 2).
    String(StringKind),
    /// `minecraft:entity`.
    Entity { single: bool, players_only: bool },
    /// `minecraft:score_holder`.
    ScoreHolder { multiple: bool },
    /// `minecraft:time`: minimum ticks (sent as int bounds without a maximum).
    Time { min: i32 },
    /// `minecraft:vec2` and `minecraft:vec3`: whole x and z get centred.
    Vec { center: bool },
    /// Registry-bound parsers (`resource`, `resource_or_tag`, `resource_selector`).
    Registry(Identifier),
    /// Loot-context parsers (`loot_table`, `loot_predicate`, `loot_modifier`, `slot_source`,
    /// `context_*_provider`): their `minecraft:context_key_set` entry.
    Context(&'static str),
}

/// An argument parser: its name in `minecraft:command_argument_type` and its properties.
#[derive(Debug, Clone, PartialEq)]
pub struct Parser {
    /// Parser name in `minecraft:command_argument_type`, e.g. `minecraft:entity`.
    pub name: &'static str,
    /// Properties.
    pub props: ParserProps,
}

impl Parser {
    /// A parser without properties.
    pub const fn plain(name: &'static str) -> Self {
        Self {
            name,
            props: ParserProps::None,
        }
    }

    /// The string parser of a kind: `brigadier:string`, the kind is sent as a properties byte.
    pub const fn string(kind: StringKind) -> Self {
        Self {
            name: names::command_argument_type::BRIGADIER_STRING,
            props: ParserProps::String(kind),
        }
    }

    /// Wire id; a parser the registry does not know goes out as `brigadier:string`.
    fn id(&self) -> i32 {
        COMMAND_ARGUMENT_TYPE
            .id(self.name)
            .or_else(|| COMMAND_ARGUMENT_TYPE.id(names::command_argument_type::BRIGADIER_STRING))
            .map_or(0, i32::from)
    }
}

fn registry_name(registry: &Registry, id: i32) -> Option<&'static str> {
    u16::try_from(id).ok().and_then(|i| registry.name(i))
}

fn bounds_flags(min: bool, max: bool) -> u8 {
    u8::from(min) | (u8::from(max) << 1)
}

impl Encode for Parser {
    fn encode(&self, out: &mut Vec<u8>) {
        write_varint(out, self.id());
        match &self.props {
            // 1.21.1 loot/resource-id arguments (loot table, predicate, modifier) send no
            // properties; `Context` is only kept for the value form and server-side parsing.
            ParserProps::None | ParserProps::Context(_) => {}
            ParserProps::String(kind) => out.push(match kind {
                StringKind::SingleWord => 0,
                StringKind::QuotablePhrase => 1,
                StringKind::GreedyPhrase => 2,
            }),
            ParserProps::Float { min, max } => {
                out.push(bounds_flags(min.is_some(), max.is_some()));
                min.iter().chain(max.iter()).for_each(|v| v.encode(out));
            }
            ParserProps::Double { min, max } => {
                out.push(bounds_flags(min.is_some(), max.is_some()));
                min.iter().chain(max.iter()).for_each(|v| v.encode(out));
            }
            ParserProps::Integer { min, max } => {
                out.push(bounds_flags(min.is_some(), max.is_some()));
                min.iter().chain(max.iter()).for_each(|v| v.encode(out));
            }
            ParserProps::Long { min, max } => {
                out.push(bounds_flags(min.is_some(), max.is_some()));
                min.iter().chain(max.iter()).for_each(|v| v.encode(out));
            }
            ParserProps::Entity {
                single,
                players_only,
            } => out.push(u8::from(*single) | (u8::from(*players_only) << 1)),
            ParserProps::ScoreHolder { multiple } => out.push(u8::from(*multiple)),
            ParserProps::Time { min } => {
                out.push(bounds_flags(true, false));
                min.encode(out);
            }
            ParserProps::Vec { center } => out.push(u8::from(*center)),
            ParserProps::Registry(registry) => registry.encode(out),
        }
    }
}

impl Decode for Parser {
    fn decode(r: &mut Reader<'_>) -> Result<Self> {
        let name = registry_name(&COMMAND_ARGUMENT_TYPE, r.varint()?)
            .ok_or(Error::Invalid("unknown argument type"))?;
        let props = match name {
            names::command_argument_type::BRIGADIER_FLOAT => {
                let f = r.u8()?;
                ParserProps::Float {
                    min: if f & 1 != 0 { Some(r.f32()?) } else { None },
                    max: if f & 2 != 0 { Some(r.f32()?) } else { None },
                }
            }
            names::command_argument_type::BRIGADIER_DOUBLE => {
                let f = r.u8()?;
                ParserProps::Double {
                    min: if f & 1 != 0 { Some(r.f64()?) } else { None },
                    max: if f & 2 != 0 { Some(r.f64()?) } else { None },
                }
            }
            names::command_argument_type::BRIGADIER_INTEGER => {
                let f = r.u8()?;
                ParserProps::Integer {
                    min: if f & 1 != 0 { Some(r.i32()?) } else { None },
                    max: if f & 2 != 0 { Some(r.i32()?) } else { None },
                }
            }
            names::command_argument_type::BRIGADIER_LONG => {
                let f = r.u8()?;
                ParserProps::Long {
                    min: if f & 1 != 0 { Some(r.i64()?) } else { None },
                    max: if f & 2 != 0 { Some(r.i64()?) } else { None },
                }
            }
            names::command_argument_type::BRIGADIER_STRING => {
                ParserProps::String(match r.u8()? {
                    0 => StringKind::SingleWord,
                    1 => StringKind::QuotablePhrase,
                    2 => StringKind::GreedyPhrase,
                    _ => return Err(Error::Invalid("unknown string argument kind")),
                })
            }
            names::command_argument_type::ENTITY => {
                let f = r.u8()?;
                ParserProps::Entity {
                    single: f & 1 != 0,
                    players_only: f & 2 != 0,
                }
            }
            names::command_argument_type::SCORE_HOLDER => ParserProps::ScoreHolder {
                multiple: r.u8()? & 1 != 0,
            },
            names::command_argument_type::TIME => {
                let f = r.u8()?;
                let min = if f & 1 != 0 { r.i32()? } else { i32::MIN };
                if f & 2 != 0 {
                    r.i32()?;
                }
                ParserProps::Time { min }
            }
            names::command_argument_type::VEC2 | names::command_argument_type::VEC3 => {
                ParserProps::Vec {
                    center: r.u8()? != 0,
                }
            }
            names::command_argument_type::RESOURCE_OR_TAG
            | names::command_argument_type::RESOURCE
            | names::command_argument_type::RESOURCE_OR_TAG_KEY
            | names::command_argument_type::RESOURCE_KEY => {
                ParserProps::Registry(Identifier::decode(r)?)
            }
            _ => ParserProps::None,
        };
        Ok(Self { name, props })
    }
}

/// What a node is.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    /// The root.
    Root,
    /// A literal word.
    Literal(String),
    /// An argument.
    Argument {
        /// Argument name.
        name: String,
        /// Its parser.
        parser: Parser,
        /// Custom suggestions (`minecraft:command_suggestion_type`): `minecraft:ask_server`
        /// asks the server, the others the client resolves itself.
        suggestions: Option<Suggestions>,
    },
}

/// The built-in suggestion providers of 1.21.1 (`SuggestionProviders`). 1.21.1 sends the
/// provider's resource location on the wire (no suggestion-type registry); unknown names ask
/// the server.
const SUGGESTION_PROVIDERS: [&str; 4] = [
    "minecraft:ask_server",
    "minecraft:all_recipes",
    "minecraft:available_sounds",
    "minecraft:summonable_entities",
];

/// A node's custom suggestions. 1.21.1 only knows named providers (`ask_server`, …); the
/// `Literal` form is kept for the server's own command tree and goes out as `ask_server`.
#[derive(Debug, Clone, PartialEq)]
pub enum Suggestions {
    /// A registered provider such as `minecraft:ask_server` or `minecraft:summonable_entities`.
    Type(&'static str),
    /// Fixed strings (server-side only in 1.21.1: the wire form is `ask_server`).
    Literal(Vec<String>),
}

impl Suggestions {
    /// The suggestion provider of a name; names the client does not know ask the server.
    pub fn named(name: &str) -> Self {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        let qualified = match name {
            "ask_server" => SUGGESTION_PROVIDERS[0],
            "all_recipes" => SUGGESTION_PROVIDERS[1],
            "available_sounds" => SUGGESTION_PROVIDERS[2],
            "summonable_entities" => SUGGESTION_PROVIDERS[3],
            _ => SUGGESTION_PROVIDERS[0],
        };
        Self::Type(qualified)
    }
}

impl Suggestions {
    /// The provider's resource location.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Type(name) => name,
            Self::Literal(_) => SUGGESTION_PROVIDERS[0],
        }
    }
}

impl Encode for Suggestions {
    fn encode(&self, out: &mut Vec<u8>) {
        Identifier::vanilla(self.name()).encode(out);
    }
}

impl Decode for Suggestions {
    fn decode(r: &mut Reader<'_>) -> Result<Self> {
        let id = Identifier::decode(r)?;
        let name = id
            .as_str()
            .strip_prefix("minecraft:")
            .unwrap_or(id.as_str());
        Ok(Self::Type(match name {
            "all_recipes" => SUGGESTION_PROVIDERS[1],
            "available_sounds" => SUGGESTION_PROVIDERS[2],
            "summonable_entities" => SUGGESTION_PROVIDERS[3],
            _ => SUGGESTION_PROVIDERS[0],
        }))
    }
}

/// One node of the commands packet.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Kind and payload.
    pub kind: NodeKind,
    /// The command can end at this node.
    pub executable: bool,
    /// The node needs a permission (`Commands.COMMAND_NODE_INSPECTOR.isRestricted`).
    pub restricted: bool,
    /// Child node indices.
    pub children: Vec<i32>,
    /// Redirect target index.
    pub redirect: Option<i32>,
}

impl Encode for Node {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut flags = match &self.kind {
            NodeKind::Root => 0,
            NodeKind::Literal(_) => flag::LITERAL,
            NodeKind::Argument { suggestions, .. } => {
                flag::ARGUMENT
                    | if suggestions.is_some() {
                        flag::CUSTOM_SUGGESTIONS
                    } else {
                        0
                    }
            }
        };
        if self.executable {
            flags |= flag::EXECUTABLE;
        }
        if self.redirect.is_some() {
            flags |= flag::REDIRECT;
        }
        if self.restricted {
            flags |= flag::RESTRICTED;
        }
        out.push(flags);
        write_len(out, self.children.len());
        for &child in &self.children {
            write_varint(out, child);
        }
        if let Some(redirect) = self.redirect {
            write_varint(out, redirect);
        }
        match &self.kind {
            NodeKind::Root => {}
            NodeKind::Literal(literal) => literal.encode(out),
            NodeKind::Argument {
                name,
                parser,
                suggestions,
            } => {
                name.encode(out);
                parser.encode(out);
                if let Some(s) = suggestions {
                    s.encode(out);
                }
            }
        }
    }
}

impl Decode for Node {
    fn decode(r: &mut Reader<'_>) -> Result<Self> {
        let flags = r.u8()?;
        let n = r.len_prefix("node children", 1 << 16, 1)?;
        let mut children = Vec::with_capacity(n);
        for _ in 0..n {
            children.push(r.varint()?);
        }
        let redirect = if flags & flag::REDIRECT != 0 {
            Some(r.varint()?)
        } else {
            None
        };
        let kind = match flags & flag::TYPE_MASK {
            0 => NodeKind::Root,
            flag::LITERAL => NodeKind::Literal(String::decode_limited(r, 32767)?),
            flag::ARGUMENT => NodeKind::Argument {
                name: String::decode_limited(r, 32767)?,
                parser: Parser::decode(r)?,
                suggestions: if flags & flag::CUSTOM_SUGGESTIONS != 0 {
                    Some(Suggestions::decode(r)?)
                } else {
                    None
                },
            },
            _ => return Err(Error::Invalid("command node type")),
        };
        Ok(Self {
            kind,
            executable: flags & flag::EXECUTABLE != 0,
            restricted: flags & flag::RESTRICTED != 0,
            children,
            redirect,
        })
    }
}

/// `ClientboundCommandsPacket.Entry` list plus the root index.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CommandTree {
    /// Nodes in breadth-first order.
    pub nodes: Vec<Node>,
    /// Index of the root node.
    pub root: i32,
}

impl Encode for CommandTree {
    fn encode(&self, out: &mut Vec<u8>) {
        write_len(out, self.nodes.len());
        for node in &self.nodes {
            node.encode(out);
        }
        write_varint(out, self.root);
    }
}

impl Decode for CommandTree {
    fn decode(r: &mut Reader<'_>) -> Result<Self> {
        let n = r.len_prefix("command nodes", 1 << 16, 2)?;
        let mut nodes = Vec::with_capacity(n);
        for _ in 0..n {
            nodes.push(Node::decode(r)?);
        }
        Ok(Self {
            nodes,
            root: r.varint()?,
        })
    }
}
