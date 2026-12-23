//! What clicks and requirements do: `[action] text <delay=20> <chance=50>`, read from the
//! lists of commands of a menu file. [`crate::run`] carries them out.

use crate::logic::items::Material;
use crate::logic::markup::{Markup, Mode};
use crate::logic::meta::Change;
use crate::logic::template::{Template, argument_at, placeholder_at};
use crate::logic::yaml::Node;

/// Commands in the order of the file.
pub type Actions = Vec<Step>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub action: Action,
    /// Ticks to wait.
    pub delay: Option<Template>,
    /// The chance in percent that it runs.
    pub chance: Option<Template>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Player,
    World,
    Everybody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// A command as the console.
    Console(Template),
    /// A command as the player.
    Player(Template),
    /// A chat message as the player.
    Chat(Template),
    Message {
        text: Markup,
        to: To,
    },
    Json {
        text: Template,
        to: To,
    },
    Bar(Markup),
    Log(Level, Template),
    /// The menu, then its arguments.
    Open(Vec<Template>),
    /// Another server of the proxy.
    Connect(Template),
    Close,
    Refresh,
    Sound {
        sound: Template,
        volume: Option<Template>,
        pitch: Option<Template>,
        to: To,
    },
    /// Takes a number of items of a material: all of them or none.
    TakeItem(Template, Template),
    Money {
        give: bool,
        amount: Template,
    },
    Exp {
        give: bool,
        amount: Template,
    },
    Permission {
        give: bool,
        node: Template,
    },
    Meta(Template),
    /// Asks for the placeholders in the text and drops the answer.
    Placeholder(Template),
    /// The id, then the duration.
    Cooldown(Template, Template),
}

impl Action {
    /// Whether it needs the player to be on the server.
    pub fn needs_player(&self) -> bool {
        !matches!(
            self,
            Action::Console(_)
                | Action::Log(..)
                | Action::Money { .. }
                | Action::Cooldown(..)
                | Action::Message {
                    to: To::Everybody,
                    ..
                }
                | Action::Json {
                    to: To::Everybody,
                    ..
                }
        )
    }

    /// Whether it acts for the player, so that its place between console commands counts.
    pub fn acts(&self) -> bool {
        matches!(
            self,
            Action::Player(_) | Action::Chat(_) | Action::Open(_) | Action::Connect(_)
        )
    }

    /// Whether what follows it in its list must not run before it: it may be refused, or
    /// never happen because the player left.
    pub fn holds_back(&self) -> bool {
        matches!(
            self,
            Action::Money { .. } | Action::TakeItem(..) | Action::Player(_) | Action::Chat(_)
        )
    }

    /// Whether it shows or uses what a console command before it may have changed, and so
    /// waits for that command. What takes something from the player never waits: leaving the
    /// server in that moment must not be a way out of paying.
    pub fn waits_for_console(&self) -> bool {
        matches!(
            self,
            Action::Console(_)
                | Action::Player(_)
                | Action::Chat(_)
                | Action::Message { .. }
                | Action::Json { .. }
                | Action::Bar(_)
                | Action::Open(_)
                | Action::Connect(_)
                | Action::Refresh
                | Action::Placeholder(_)
        )
    }
}

/// The steps from a delayed one on, which wait for it: it runs at once when they do, the
/// others after what is left of their own delays.
pub fn held(steps: &[Step], waited: u64, delay_of: impl Fn(&Step) -> u64) -> Vec<Step> {
    let mut held = steps.to_vec();
    for (at, step) in held.iter_mut().enumerate() {
        let left = delay_of(step).saturating_sub(waited);
        step.delay = (at > 0 && left > 0).then(|| Template::parse(&left.to_string()));
    }
    if let Some(first) = held.first_mut() {
        // Its chance was drawn already.
        first.chance = None;
    }
    held
}

/// Reads the list at `key`; no key is an empty list. A list with a command that cannot be
/// read is empty as a whole: without its `[takemoney]` the rest must not run.
pub fn read(node: &Node<'_>, key: &str, mode: Mode) -> Actions {
    let Some(list) = node.get(key) else {
        return Actions::new();
    };
    let lines = list.all_texts();
    let mut broken = lines.is_none();
    let mut steps = Actions::new();
    for line in lines.unwrap_or_default() {
        if line.trim().is_empty() {
            continue;
        }
        match parse(&line, mode) {
            Ok(step) => steps.push(step),
            Err(problem) => {
                broken = true;
                list.problem(format_args!("`{line}` cannot be read: {problem}"));
            }
        }
    }
    if broken {
        list.problem("none of these commands run until all of them can be read");
        steps.clear();
    }
    steps
}

/// Reads one command.
pub fn parse(line: &str, mode: Mode) -> Result<Step, String> {
    let mut line = line.trim().to_owned();
    let delay = take_tag(&mut line, "delay");
    let chance = take_tag(&mut line, "chance");
    let (name, text) = line
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .ok_or("a command starts with its action, as `[message] Hello`")?;
    let text = text.trim();
    let action = action(&name.trim().to_ascii_lowercase(), text, mode)?;
    Ok(Step {
        action,
        delay,
        chance,
    })
}

/// Cuts `<name=value>` out of a line.
fn take_tag(line: &mut String, name: &str) -> Option<Template> {
    let start = line.to_ascii_lowercase().find(&format!("<{name}="))?;
    let value_at = start + name.len() + 2;
    let end = value_at + line.get(value_at..)?.find('>')?;
    let value = Template::parse(line.get(value_at..end)?.trim());
    line.replace_range(start..=end, "");
    *line = line.trim().to_owned();
    Some(value)
}

fn action(name: &str, text: &str, mode: Mode) -> Result<Action, String> {
    let need = |what: &str| {
        if text.is_empty() {
            Err(format!("{what} is missing"))
        } else {
            Ok(Template::parse(text))
        }
    };
    let command = || need("the command").map(|_| Template::parse(text.trim_start_matches('/')));
    let message = |mode, to| Action::Message {
        text: Markup::parse(text, mode),
        to,
    };
    Ok(match name {
        "console" => Action::Console(command()?),
        "player" | "commandevent" => Action::Player(command()?),
        "chat" => Action::Chat(need("the text")?),
        "message" => message(mode, To::Player),
        "minimessage" => message(Mode::Mini, To::Player),
        "broadcast" => message(mode, To::Everybody),
        "minibroadcast" => message(Mode::Mini, To::Everybody),
        "json" => Action::Json {
            text: need("the JSON text")?,
            to: To::Player,
        },
        "jsonbroadcast" | "broadcastjson" => Action::Json {
            text: need("the JSON text")?,
            to: To::Everybody,
        },
        "actionbar" => Action::Bar(Markup::parse(text, mode)),
        "log" => {
            let (level, rest) = text.split_once(' ').unwrap_or((text, ""));
            let (level, rest) = match level.to_ascii_uppercase().as_str() {
                "INFO" => (Level::Info, rest),
                "WARN" | "WARNING" => (Level::Warning, rest),
                "ERROR" | "SEVERE" => (Level::Error, rest),
                _ => (Level::Info, text),
            };
            Action::Log(level, Template::parse(rest))
        }
        "openguimenu" | "openmenu" => match words(text) {
            words if words.is_empty() => return Err("the name of the menu is missing".into()),
            words => Action::Open(words),
        },
        "connect" => Action::Connect(need("the server")?),
        "close" => Action::Close,
        "refresh" => Action::Refresh,
        "sound" | "rawsound" => return sound(text, To::Player),
        "broadcastsound" | "broadcastrawsound" => return sound(text, To::Everybody),
        "broadcastsoundworld" | "broadcastrawsoundworld" => return sound(text, To::World),
        "givemoney" | "takemoney" => Action::Money {
            give: name == "givemoney",
            amount: need("the amount")?,
        },
        "giveexp" | "takeexp" => Action::Exp {
            give: name == "giveexp",
            amount: need("the amount")?,
        },
        "givepermission" | "takepermission" => Action::Permission {
            give: name == "givepermission",
            node: need("the permission")?,
        },
        "meta" => {
            let change = need("the change")?;
            if let Some(text) = change.as_static() {
                Change::parse(text)?;
            }
            Action::Meta(change)
        }
        "placeholder" => Action::Placeholder(need("the placeholder")?),
        "ephemeralcooldown" => return cooldown(text),
        "takeitem" => return take_item(text),
        _ => return Err(format!("the action `[{name}]` is unknown")),
    })
}

/// `<sound> [volume] [pitch]`.
fn sound(text: &str, to: To) -> Result<Action, String> {
    let mut words = words(text).into_iter();
    Ok(Action::Sound {
        sound: words.next().ok_or("the sound is missing")?,
        volume: words.next(),
        pitch: words.next(),
        to,
    })
}

/// `<material> [amount]`.
fn take_item(text: &str) -> Result<Action, String> {
    let mut words = words(text).into_iter();
    let (Some(material), amount, None) = (words.next(), words.next(), words.next()) else {
        return Err("a material and an amount are expected, as `emerald 5`".into());
    };
    if let Some(name) = material.as_static()
        && !matches!(Material::parse(name), Material::Item(_))
    {
        return Err(format!("`{name}` is no item"));
    }
    let amount = amount.unwrap_or_else(|| Template::parse("1"));
    Ok(Action::TakeItem(material, amount))
}

/// `<id> <duration>`.
fn cooldown(text: &str) -> Result<Action, String> {
    let mut words = words(text).into_iter();
    match (words.next(), words.next(), words.next()) {
        (Some(id), Some(duration), None) => Ok(Action::Cooldown(id, duration)),
        _ => Err("an id and a duration are expected, as `daily 24h`".into()),
    }
}

/// The words of a text as texts of their own. Blanks inside a placeholder do not split it, and
/// values are filled in later, so a value with blanks stays one word.
pub fn words(text: &str) -> Vec<Template> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = rest.get(c.len_utf8()..).unwrap_or_default();
        let inner = match c {
            '%' => placeholder_at(after),
            '{' => argument_at(after),
            _ => None,
        };
        let len = inner.map_or(c.len_utf8(), |inner| inner.len() + 2);
        if c.is_whitespace() {
            if !word.is_empty() {
                out.push(Template::parse(&std::mem::take(&mut word)));
            }
        } else {
            word.push_str(rest.get(..len).unwrap_or_default());
        }
        rest = rest.get(len..).unwrap_or_default();
    }
    if !word.is_empty() {
        out.push(Template::parse(&word));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::template::testing::Fixed;

    fn step(line: &str) -> Step {
        parse(line, Mode::Auto).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn reads_every_action() {
        for line in [
            "[console] say hi",
            "[player] /spawn",
            "[commandevent] spawn",
            "[chat] hello",
            "[message] &aHi",
            "[message]",
            "[minimessage] <red>x",
            "[broadcast] x",
            "[minibroadcast] x",
            "[json] {\"text\":\"x\"}",
            "[jsonbroadcast] \"x\"",
            "[broadcastjson] \"x\"",
            "[actionbar] x",
            "[log] WARNING x",
            "[openguimenu] shop",
            "[openmenu] shop a b",
            "[connect] lobby",
            "[close]",
            "[refresh]",
            "[sound] UI_BUTTON_CLICK 1 2",
            "[rawsound] a:b",
            "[broadcastsound] X",
            "[broadcastrawsound] X",
            "[broadcastsoundworld] X",
            "[broadcastrawsoundworld] X",
            "[givemoney] 5",
            "[takemoney] %a_b%",
            "[giveexp] 5L",
            "[takeexp] 5",
            "[givepermission] a.b",
            "[takepermission] a.b",
            "[meta] set a INTEGER 5",
            "[meta] switch a",
            "[placeholder] %a_b%",
            "[ephemeralcooldown] daily 24h",
        ] {
            step(line);
        }
    }

    #[test]
    fn explains_mistakes() {
        for (line, why) in [
            ("say hi", "starts with its action"),
            ("[mesage] hi", "unknown"),
            ("[console]", "missing"),
            ("[meta] set a WORD x", "no type"),
            ("[ephemeralcooldown] daily", "duration"),
            ("[openmenu]", "missing"),
        ] {
            let error = parse(line, Mode::Auto).unwrap_err();
            assert!(error.contains(why), "{line}: {error}");
        }
    }

    #[test]
    fn tags_are_cut_out() {
        let s = step("[message] <gold>Hi <delay=20> there<chance=%a_b%>");
        assert_eq!(s.delay, Some(Template::parse("20")));
        assert_eq!(s.chance, Some(Template::parse("%a_b%")));
        assert_eq!(s.action, step("[message] <gold>Hi  there").action);
        assert_eq!(step("[CLOSE]<DELAY=5>").delay, Some(Template::parse("5")));
    }

    #[test]
    fn commands_lose_their_slash() {
        assert_eq!(
            step("[player] /spawn").action,
            step("[player] spawn").action
        );
    }

    #[test]
    fn words_keep_placeholders_whole() {
        let values = Fixed::new(&[("math_1 + 2", "3"), ("{name}", "two words")]);
        let shown: Vec<String> = words("shop  %math_1 + 2% {name} 100% x")
            .iter()
            .map(|w| w.render(&values))
            .collect();
        assert_eq!(shown, ["shop", "3", "two words", "100%", "x"]);
    }

    #[test]
    fn payments_never_wait_for_the_console() {
        for line in [
            "[takemoney] 5",
            "[takeexp] 5",
            "[meta] switch a",
            "[ephemeralcooldown] a 5",
        ] {
            assert!(!step(line).action.waits_for_console(), "{line}");
        }
        assert!(step("[message] x").action.waits_for_console());
        assert!(!step("[console] x").action.needs_player());
    }

    #[test]
    fn one_unreadable_command_locks_its_list() {
        let yaml = crate::logic::yaml::parse(
            "a: ['[takemony] 5', '[console] give x diamond']\nb: ['[close]', [x, y]]\n",
        )
        .unwrap();
        let problems = crate::logic::yaml::Problems::default();
        let root = Node::root(&yaml, &problems);
        assert!(read(&root, "a", Mode::Auto).is_empty());
        assert!(read(&root, "b", Mode::Auto).is_empty());
        assert_eq!(problems.into_list().len(), 4);
    }

    #[test]
    fn a_delayed_payment_holds_back_the_rest() {
        let steps: Vec<Step> = [
            "[takemoney] 5 <delay=20> <chance=50>",
            "[message] a",
            "[console] give x <delay=60>",
        ]
        .map(step)
        .to_vec();
        let delay_of = |s: &Step| {
            s.delay
                .as_ref()
                .and_then(|d| d.as_static()?.parse().ok())
                .unwrap_or(0)
        };
        let rest = held(&steps, 20, delay_of);
        assert_eq!(rest.iter().map(delay_of).collect::<Vec<_>>(), [0, 0, 40]);
        assert!(rest[0].chance.is_none());
        assert!(steps[0].action.holds_back() && !steps[1].action.holds_back());
    }

    #[test]
    fn taking_items_is_read() {
        assert_eq!(step("[takeitem] emerald"), step("[takeitem] emerald 1"));
        assert!(parse("[takeitem] air 1", Mode::Auto).is_err());
        assert!(parse("[takeitem]", Mode::Auto).is_err());
        assert!(!step("[takeitem] emerald 5").action.waits_for_console());
    }
}
