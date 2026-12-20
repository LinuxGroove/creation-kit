//! A small game's types, and what the checker says about creations using them.

use std::collections::BTreeMap;

use ck_check::{check, Types};

const SOURCE: &str = "export type Round = {
\tprompt: (text: string) -> (),
\tseconds: (n: number) -> (),
}

export type Net = {
\tsend: (player: number, msg: string) -> (),
}

export type ClientNet = {
\tsend: (msg: string) -> (),
}

return {}
";

const TYPES: Types = Types { prefix: "bell", source: SOURCE, modules: &[("round", "Round"), ("net", "Net")], client: &[("net", "ClientNet")] };

fn files(list: &[(&str, &str)]) -> BTreeMap<String, String> {
    list.iter().map(|(n, s)| (n.to_string(), s.to_string())).collect()
}

#[test]
fn good_code_has_no_hints() {
    let f = files(&[("main.luau", "local round = require(\"@bell/round@0.1\")\nlocal util = require(\"util\")\nround.prompt(\"Name a soup\")\nround.seconds(util.n)\n"), ("util.luau", "return { n = 30 }\n")]);
    let (hints, gave_up) = check(&TYPES, &f, None);
    assert!(hints.is_empty() && gave_up.is_empty(), "{hints:?} {gave_up:?}");
}

#[test]
fn sure_mistakes_become_plain_hints() {
    let f = files(&[("main.luau", "local round = require(\"@bell/round\")\nround.promt(\"Name a soup\")\nround.seconds(\"thirty\")\nround.prompt()\nprnt(\"hi\")\n")]);
    let (hints, _) = check(&TYPES, &f, None);
    let text: Vec<String> = hints.iter().map(|h| h.to_string()).collect();
    assert!(text.iter().any(|h| h == "main.luau line 2: round has no promt (did you mean round.prompt?)"), "{text:?}");
    assert!(text.iter().any(|h| h.starts_with("main.luau line 3: this should be a number")), "{text:?}");
    assert!(text.iter().any(|h| h.starts_with("main.luau line 4: this call takes 1 value")), "{text:?}");
    assert!(text.iter().any(|h| h == "main.luau line 5: there's nothing called prnt here (did you mean print?)"), "{text:?}");
}

#[test]
fn a_client_half_gets_its_own_types() {
    let code = "local net = require(\"@bell/net\")\nnet.send(\"hello\")\n";
    let f = files(&[("main.luau", code), ("client.luau", code)]);
    let (hints, _) = check(&TYPES, &f, Some("client.luau"));
    // the host's send takes a player first; the client's only the message
    assert!(hints.iter().any(|h| h.file == "main.luau"), "{hints:?}");
    assert!(!hints.iter().any(|h| h.file == "client.luau"), "{hints:?}");
}
