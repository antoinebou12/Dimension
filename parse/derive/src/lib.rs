//! `#[derive(ToJson, FromJson)]` for the module `json` of the crate `parse`.
//!
//! Works for structs with named fields, for enums without fields (as a text), and for enums with a
//! `tag`, whose variants have named fields or one other struct. The attribute `json` changes how they look:
//!
//! | On | Attribute | Meaning |
//! |----|-----------|---------|
//! | type | `default` | Missing fields are as in `Self::default()` |
//! | type | `strict` | Fields that do not exist are an error |
//! | type | `tag = "type"` | The key that names the variant |
//! | type | `rename_all = "snake_case"` | Names of the variants, or `"lowercase"` |
//! | field | `default`, `default = path` | A missing field is the default, or what this function returns |
//! | field | `rename = "type"` | Another key |
//! | field | `skip_if = path` | Not written if this function says so |
//! | field | `skip` | Neither written nor read |
//! | field | `flatten` | Its fields stand between the others |

use proc_macro::token_stream::IntoIter;
use proc_macro::{Delimiter, TokenStream, TokenTree};
use std::collections::HashMap;
use std::fmt::Write;
use std::iter::Peekable;

type Tokens = Peekable<IntoIter>;

/// Attributes, with their values if they have one.
type Options = HashMap<String, String>;

struct Field {
    name: String,
    key: String,
    options: Options,
}

struct Variant {
    name: String,
    key: String,
    fields: Vec<Field>,
    /// Holds another struct, whose fields stand next to the tag.
    holds: bool,
}

enum Shape {
    Struct(Vec<Field>),
    Enum(Vec<Variant>),
}

struct Input {
    name: String,
    options: Options,
    shape: Shape,
}

/// Implements `parse::json::ToJson`.
#[proc_macro_derive(ToJson, attributes(json))]
pub fn to_json(input: TokenStream) -> TokenStream {
    derive(input, write_type)
}

/// Implements `parse::json::FromJson`.
#[proc_macro_derive(FromJson, attributes(json))]
pub fn from_json(input: TokenStream) -> TokenStream {
    derive(input, read_type)
}

fn derive(input: TokenStream, make: fn(&Input) -> Result<String, String>) -> TokenStream {
    let code = parse(input).and_then(|input| make(&input));
    let code = code.unwrap_or_else(|e| format!("compile_error!({e:?});"));
    code.parse().expect("the generated code is Rust")
}

// ---- Reading the type

fn parse(input: TokenStream) -> Result<Input, String> {
    let mut tokens = input.into_iter().peekable();
    let options = attributes(&mut tokens);
    visibility(&mut tokens);
    let word = ident(&mut tokens)?;
    let name = ident(&mut tokens)?;
    let body = match tokens.next() {
        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => g.stream(),
        _ => return Err(format!("{name} needs named fields and no generics")),
    };
    let shape = match word.as_str() {
        "struct" => Shape::Struct(fields(body)?),
        "enum" => Shape::Enum(variants(body, &options)?),
        _ => return Err(format!("{name} is neither a struct nor an enum")),
    };
    Ok(Input {
        name,
        options,
        shape,
    })
}

fn is_punct(token: Option<&TokenTree>, c: char) -> bool {
    matches!(token, Some(TokenTree::Punct(p)) if p.as_char() == c)
}

fn ident(tokens: &mut Tokens) -> Result<String, String> {
    match tokens.next() {
        Some(TokenTree::Ident(name)) => Ok(name.to_string()),
        other => Err(format!("expected a name, not {other:?}")),
    }
}

fn visibility(tokens: &mut Tokens) {
    if matches!(tokens.peek(), Some(TokenTree::Ident(i)) if i.to_string() == "pub") {
        tokens.next();
        if matches!(tokens.peek(), Some(TokenTree::Group(_))) {
            tokens.next();
        }
    }
}

/// Reads all attributes and doc comments that come next.
fn attributes(tokens: &mut Tokens) -> Options {
    let mut options = Options::new();
    while is_punct(tokens.peek(), '#') {
        tokens.next();
        let Some(TokenTree::Group(attribute)) = tokens.next() else {
            continue;
        };
        let mut inside = attribute.stream().into_iter();
        let is_ours = matches!(inside.next(), Some(TokenTree::Ident(i)) if i.to_string() == "json");
        if let (true, Some(TokenTree::Group(list))) = (is_ours, inside.next()) {
            let mut list = list.stream().into_iter().peekable();
            while let Some(key) = list.next() {
                let mut value = TokenStream::new();
                if is_punct(list.peek(), '=') {
                    list.next();
                    while list.peek().is_some() && !is_punct(list.peek(), ',') {
                        value.extend(list.next());
                    }
                }
                list.next();
                let value = value.to_string().trim_matches('"').to_string();
                options.insert(key.to_string(), value);
            }
        }
    }
    options
}

fn fields(body: TokenStream) -> Result<Vec<Field>, String> {
    let mut tokens = body.into_iter().peekable();
    let mut fields = Vec::new();
    while tokens.peek().is_some() {
        let options = attributes(&mut tokens);
        visibility(&mut tokens);
        let name = ident(&mut tokens)?;
        // Nothing depends on the type. A comma between angle brackets still belongs to it.
        let mut depth = 0;
        for token in tokens.by_ref() {
            match token {
                TokenTree::Punct(p) if p.as_char() == '<' => depth += 1,
                TokenTree::Punct(p) if p.as_char() == '>' => depth -= 1,
                TokenTree::Punct(p) if p.as_char() == ',' && depth == 0 => break,
                _ => {}
            }
        }
        let key = options.get("rename").cloned();
        fields.push(Field {
            key: key.unwrap_or_else(|| name.trim_start_matches("r#").into()),
            name,
            options,
        });
    }
    Ok(fields)
}

fn variants(body: TokenStream, options: &Options) -> Result<Vec<Variant>, String> {
    let mut tokens = body.into_iter().peekable();
    let mut variants = Vec::new();
    while tokens.peek().is_some() {
        let own = attributes(&mut tokens);
        let name = ident(&mut tokens)?;
        let (mut inside, mut holds) = (Vec::new(), false);
        for token in tokens.by_ref() {
            match token {
                TokenTree::Punct(p) if p.as_char() == ',' => break,
                TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                    inside = fields(g.stream())?;
                }
                TokenTree::Group(_) => holds = true,
                _ => {}
            }
        }
        if (holds || !inside.is_empty()) && !options.contains_key("tag") {
            return Err(format!("{name} has fields, so its enum needs a tag"));
        }
        let key = match (own.get("rename"), options.get("rename_all")) {
            (Some(key), _) => key.clone(),
            (_, Some(style)) if style == "snake_case" => snake_case(&name),
            (_, Some(style)) if style == "lowercase" => name.to_lowercase(),
            (_, Some(style)) => return Err(format!("rename_all does not know {style}")),
            _ => name.clone(),
        };
        variants.push(Variant {
            name,
            key,
            fields: inside,
            holds,
        });
    }
    Ok(variants)
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

// ---- Writing the code

/// `place` tells how to get a reference to a field.
fn write_fields(fields: &[Field], place: impl Fn(&str) -> String) -> String {
    let mut code = String::new();
    for f in fields.iter().filter(|f| !f.options.contains_key("skip")) {
        let (at, key) = (place(&f.name), &f.key);
        let value = format!("::parse::json::ToJson::to_json({at})");
        let line = match f.options.get("skip_if") {
            _ if f.options.contains_key("flatten") => {
                format!("all_fields.extend(::parse::json::entries({value}).unwrap_or_default());")
            }
            Some(skip) => {
                format!("if !{skip}({at}) {{ all_fields.insert({key:?}.into(), {value}); }}")
            }
            None => format!("all_fields.insert({key:?}.into(), {value});"),
        };
        code += &line;
    }
    code
}

fn write_type(input: &Input) -> Result<String, String> {
    let name = &input.name;
    let new = "let mut all_fields = ::parse::json::Map::new();";
    let end = "::parse::json::Value::Object(all_fields)";
    let body = match &input.shape {
        Shape::Struct(fields) => {
            let lines = write_fields(fields, |f| format!("&self.{f}"));
            format!("{new} {lines} {end}")
        }
        Shape::Enum(variants) => {
            let mut arms = String::new();
            for v in variants {
                let (name, key) = (&v.name, &v.key);
                let Some(tag) = input.options.get("tag") else {
                    let _ = write!(arms, "Self::{name} => {key:?}.into(),");
                    continue;
                };
                let first = format!("all_fields.insert({tag:?}.into(), {key:?}.into());");
                if v.holds {
                    let value = "::parse::json::ToJson::to_json(inner)";
                    let _ = write!(
                        arms,
                        "Self::{name}(inner) => {{
                            let mut all_fields = ::parse::json::entries({value}).unwrap_or_default();
                            {first} {end}
                        }}"
                    );
                    continue;
                }
                let names: String = v.fields.iter().map(|f| format!("{},", f.name)).collect();
                let lines = write_fields(&v.fields, str::to_string);
                let _ = write!(
                    arms,
                    "Self::{name} {{ {names} }} => {{ {new} {first} {lines} {end} }}"
                );
            }
            format!("match self {{ {arms} }}")
        }
    };
    Ok(format!(
        "#[automatically_derived] #[allow(unused_variables, unused_mut)]
        impl ::parse::json::ToJson for {name} {{
            fn to_json(&self) -> ::parse::json::Value {{ {body} }}
        }}"
    ))
}

/// Takes the fields out of `all_fields` and makes `path` of them.
fn read_fields(fields: &[Field], path: &str, options: &Options) -> String {
    let mut code = String::new();
    let whole = options.contains_key("default");
    if whole {
        code += "let usual = <Self as Default>::default();";
    }
    // What is left over after all others.
    let (rest, own): (Vec<_>, Vec<_>) = fields
        .iter()
        .partition(|f| f.options.contains_key("flatten"));
    for f in own {
        let (name, key) = (&f.name, &f.key);
        let local = name.trim_start_matches("r#");
        let take = format!("::parse::json::take(&mut all_fields, {key:?})?");
        let value = match f.options.get("default").map(String::as_str) {
            _ if f.options.contains_key("skip") => "Default::default()".into(),
            Some("") => format!("{take}.unwrap_or_default()"),
            Some(path) => format!("{take}.unwrap_or_else({path})"),
            None if whole => format!("{take}.unwrap_or(usual.{name})"),
            None => format!("::parse::json::need(&mut all_fields, {key:?})?"),
        };
        let _ = write!(code, "let own_{local} = {value};");
    }
    if options.contains_key("strict") {
        code += "if let Some(key) = all_fields.keys().next() {
            return Err(::parse::json::JsonError::new(\"this does not exist\").at(key));
        }";
    }
    for f in rest {
        let local = f.name.trim_start_matches("r#");
        let _ = write!(
            code,
            "let own_{local} = ::parse::json::FromJson::from_json(::parse::json::Value::Object(all_fields))?;"
        );
    }
    let pairs = fields.iter().map(|f| {
        let local = f.name.trim_start_matches("r#");
        format!("{}: own_{local},", f.name)
    });
    let pairs: String = pairs.collect();
    format!("{code} Ok({path} {{ {pairs} }})")
}

fn read_type(input: &Input) -> Result<String, String> {
    let name = &input.name;
    let entries = "let mut all_fields = ::parse::json::entries(value)?;";
    let body = match &input.shape {
        Shape::Struct(fields) => {
            let lines = read_fields(fields, "Self", &input.options);
            format!("{entries} {lines}")
        }
        Shape::Enum(variants) => {
            let keys: Vec<_> = variants.iter().map(|v| &v.key).collect();
            let mut arms = String::new();
            for v in variants {
                let path = format!("Self::{}", v.name);
                let lines = if v.holds {
                    let rest = "::parse::json::Value::Object(all_fields)";
                    format!("::parse::json::FromJson::from_json({rest}).map({path})")
                } else {
                    read_fields(&v.fields, &path, &Options::new())
                };
                let _ = write!(arms, "{:?} => {{ {lines} }}", v.key);
            }
            let (word, at) = match input.options.get("tag") {
                Some(tag) => (
                    format!(
                        "{entries} let word: String = ::parse::json::need(&mut all_fields, {tag:?})?;"
                    ),
                    format!(".at({tag:?})"),
                ),
                None => (
                    "let word: String = ::parse::json::FromJson::from_json(value)?;".into(),
                    String::new(),
                ),
            };
            format!(
                "{word} match word.as_str() {{
                    {arms}
                    other => Err(::parse::json::unknown(other, &{keys:?}){at}),
                }}"
            )
        }
    };
    Ok(format!(
        "#[automatically_derived] #[allow(unused_variables, unused_mut)]
        impl ::parse::json::FromJson for {name} {{
            fn from_json(
                value: ::parse::json::Value,
            ) -> Result<Self, ::parse::json::JsonError> {{ {body} }}
        }}"
    ))
}
