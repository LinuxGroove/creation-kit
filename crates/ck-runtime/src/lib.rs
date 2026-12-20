//! The sandbox a game's creations run in. A game makes one Luau VM per
//! creation and builds its own API modules into it; this crate is what every
//! game's sandbox has in common:
//!
//! - `Api`: the game's modules and their versions, and `require("@game/x@1.2")`
//!   checked against them, so a creation that needs a newer module says so
//!   plainly instead of failing somewhere later.
//! - `own_file`: `require` of the creation's own files, each run once.
//! - `print_to`: where `print` goes (the game's log for that creation).
//! - `lock_down`: no loading code from strings, no reaching other creations'
//!   environments; Luau's sandbox mode for the rest.
//! - `Slice`: how long code may run before the interrupt stops it, without
//!   holding a busy machine's time against the creation.
//! - `tidy_error`: an error as one line a maker can read.
//!
//! The game sets the memory cap (`Lua::set_memory_limit`) and the interrupt
//! that asks its `Slice`; both are a line each and the numbers are the game's.

use std::collections::BTreeMap;
use std::time::Duration;

use mlua::{Lua, Table, Value};

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

/// How many slices of wall time a slice may stretch to while the machine is
/// busy elsewhere, if the code itself ran for less than its slice.
pub const BUSY_STRETCH: u32 = 8;

/// A slice of time for a creation's code to run in. The clock on the wall
/// says when it's up; past that, a slice that ran over only because the
/// machine gave the core to something else (other threads, other programs,
/// a busy server) isn't held against the creation, so long as the code itself
/// ran for less than its slice and the wall says less than `BUSY_STRETCH`
/// slices. Where a thread's own time can't be read, the wall alone decides.
#[derive(Clone, Copy, Debug)]
pub struct Slice {
    start: Instant,
    ran: Option<Duration>,
    length: Duration,
}

impl Slice {
    pub fn new(length: Duration) -> Slice {
        Slice { start: Instant::now(), ran: thread_time(), length }
    }

    /// Gives back time the game spent on the creation's behalf, so that
    /// isn't counted as the creation's own.
    pub fn grant(&mut self, spent: Duration) {
        self.start += spent;
        if let Some(r) = &mut self.ran {
            *r += spent;
        }
    }

    /// Whether the slice is used up. Cheap until the wall says it's up.
    pub fn over(&self) -> bool {
        let wall = self.start.elapsed();
        if wall <= self.length {
            return false;
        }
        if wall > self.length * BUSY_STRETCH {
            return true;
        }
        match (self.ran, thread_time()) {
            (Some(a), Some(b)) => b.saturating_sub(a) > self.length,
            _ => true,
        }
    }
}

/// The time this thread has run on a core.
pub fn thread_time() -> Option<Duration> {
    #[cfg(unix)]
    {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: clock_gettime only writes the timespec it's given
        if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) } == 0 {
            return Some(Duration::new(t.tv_sec as u64, t.tv_nsec as u32));
        }
    }
    None
}

/// A runtime error with a message for the maker.
pub fn bad(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(msg.into())
}

/// A game's API: the prefix its modules are required by (`@potluck/world`),
/// its name as players know it (for "update Potluck"), and each module with
/// its major version and newest minor. Minors only add, so a creation that
/// needs `world@0.12` runs on any `0.12` or later `0.x`.
#[derive(Clone, Copy, Debug)]
pub struct Api {
    pub prefix: &'static str,
    pub game: &'static str,
    pub modules: &'static [(&'static str, u32, u32)],
}

impl Api {
    /// The module a `require` names, once its version is one this game has;
    /// None for one of the creation's own files.
    pub fn module(&self, name: &str) -> mlua::Result<Option<&'static str>> {
        let Some(m) = name.strip_prefix('@').and_then(|n| n.strip_prefix(self.prefix)).and_then(|n| n.strip_prefix('/')) else { return Ok(None) };
        let p = self.prefix;
        let (module, version) = m.split_once('@').unwrap_or((m, ""));
        let Some((found, major, minor)) = self.modules.iter().find(|(n, _, _)| *n == module) else {
            let all: Vec<&str> = self.modules.iter().map(|m| m.0).collect();
            return Err(bad(format!("there's no module called @{p}/{module} (there are: {})", all.join(", "))));
        };
        if !version.is_empty() {
            let Some((want_major, want_minor)) = version_of(version) else { return Err(bad(format!("can't read the version in \"{name}\""))) };
            if want_major != *major || want_minor > *minor {
                return Err(bad(format!("this creation needs @{p}/{module} {version}, and this game has {major}.{minor}: update {}", self.game)));
            }
        }
        Ok(Some(found))
    }

    /// The newest version of a module this game has, as "major.minor".
    pub fn version(&self, module: &str) -> Option<String> {
        self.modules.iter().find(|(n, _, _)| *n == module).map(|(_, a, b)| format!("{a}.{b}"))
    }
}

/// "1.2" or "1" as (major, minor).
pub fn version_of(s: &str) -> Option<(u32, u32)> {
    let mut it = s.trim().split('.');
    let major = it.next()?.parse().ok()?;
    let minor = match it.next() {
        Some(m) => m.parse().ok()?,
        None => 0,
    };
    Some((major, minor))
}

/// Whether a module at version `have` serves a creation that needs `want`:
/// the same major, and any minor up to ours (minors only add, in 0.x as from
/// 1.0), as `Api::module` checks it at `require`.
pub fn version_ok(want: &str, have: &str) -> bool {
    match (version_of(want), version_of(have)) {
        (Some((wm, wn)), Some((hm, hn))) => wm == hm && wn <= hn,
        _ => false,
    }
}

/// Runs one of the creation's own files for `require`, once.
pub fn own_file(lua: &Lua, files: &BTreeMap<String, String>, cache: &Table, name: &str) -> mlua::Result<Value> {
    let file = name.trim_start_matches("./");
    let file = if file.ends_with(".luau") { file.to_string() } else { format!("{file}.luau") };
    if let Some(v) = cache.get::<Option<Value>>(file.as_str())? {
        return Ok(v);
    }
    let src = files.get(&file).ok_or_else(|| bad(format!("there's no file called {file} in this creation")))?;
    let v: Value = lua.load(src.as_str()).set_name(format!("@{file}")).eval()?;
    let v = if v.is_nil() { Value::Boolean(true) } else { v };
    cache.set(file.as_str(), v.clone())?;
    Ok(v)
}

/// Sends what the creation prints to `log`, a line at a time.
pub fn print_to(lua: &Lua, log: impl Fn(String) + Send + 'static) -> mlua::Result<()> {
    lua.globals().set(
        "print",
        lua.create_function(move |lua, args: mlua::Variadic<Value>| {
            let line: Vec<String> = args.iter().map(|v| lua.coerce_string(v.clone()).ok().flatten().map(|s| s.to_string_lossy()).unwrap_or_else(|| format!("{v:?}"))).collect();
            log(line.join(" "));
            Ok(())
        })?,
    )
}

/// Creations load code only through require, from their own files, and
/// keep to their own environment. Call it last, once the globals are set.
pub fn lock_down(lua: &Lua) -> mlua::Result<()> {
    for name in ["loadstring", "getfenv", "setfenv", "collectgarbage", "newproxy"] {
        lua.globals().set(name, Value::Nil)?;
    }
    lua.sandbox(true)
}

/// An error as the first line of what went wrong, which says where.
pub fn tidy_error(e: &mlua::Error) -> String {
    let s = match e {
        mlua::Error::CallbackError { cause, .. } => return tidy_error(cause),
        mlua::Error::RuntimeError(s) | mlua::Error::SyntaxError { message: s, .. } => s.clone(),
        mlua::Error::MemoryError(_) => "this creation used too much memory".into(),
        other => other.to_string(),
    };
    s.lines().next().unwrap_or("").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const API: Api = Api { prefix: "bell", game: "Dinner Bell", modules: &[("round", 0, 3), ("store", 0, 1)] };

    #[test]
    fn requires_check_the_version() {
        assert_eq!(API.module("@bell/round").unwrap(), Some("round"));
        assert_eq!(API.module("@bell/round@0.2").unwrap(), Some("round"));
        assert_eq!(API.module("helpers").unwrap(), None);
        assert_eq!(API.module("@potluck/world").unwrap(), None, "another game's prefix is a file name, which then isn't found");
        let e = API.module("@bell/round@0.4").unwrap_err().to_string();
        assert!(e.contains("needs @bell/round 0.4, and this game has 0.3: update Dinner Bell"), "{e}");
        assert!(API.module("@bell/round@1.0").is_err(), "majors don't mix");
        assert!(API.module("@bell/phone").unwrap_err().to_string().contains("there are: round, store"));
        assert!(API.module("@bell/round@x").is_err());
        assert_eq!(API.version("round").as_deref(), Some("0.3"));
        assert!(version_ok("0.2", "0.3") && version_ok("1", "1.0") && !version_ok("0.4", "0.3") && !version_ok("1.0", "0.9") && !version_ok("?", "0.1"));
    }

    #[test]
    fn a_locked_down_sandbox_has_no_way_out() {
        let lua = Lua::new();
        let said = Arc::new(Mutex::new(Vec::new()));
        let s = said.clone();
        print_to(&lua, move |l| s.lock().unwrap().push(l)).unwrap();
        let mut files = BTreeMap::new();
        files.insert("helper.luau".to_string(), "print('helper ran') return { n = 7 }".to_string());
        let cache = lua.create_table().unwrap();
        let f = files.clone();
        let req = lua.create_function(move |lua, name: String| {
            if let Some(m) = API.module(&name)? {
                return Ok(Value::String(lua.create_string(m)?));
            }
            own_file(lua, &f, &cache, &name)
        });
        lua.globals().set("require", req.unwrap()).unwrap();
        lock_down(&lua).unwrap();
        lua.load(
            "local a = require('helper') local b = require('./helper.luau')
             print(a.n, tostring(a == b), require('@bell/store'), tostring(loadstring == nil and getfenv == nil and io == nil and os.execute == nil))",
        )
        .exec()
        .unwrap();
        assert_eq!(*said.lock().unwrap(), vec!["helper ran".to_string(), "7 true store true".to_string()]);
        let e = lua.load("require('missing')").exec().unwrap_err();
        assert_eq!(tidy_error(&e), "there's no file called missing.luau in this creation");
        let e = lua.load("local x = ").exec().unwrap_err();
        assert!(!tidy_error(&e).contains('\n'));
    }

    #[test]
    fn a_slice_runs_out_while_running() {
        let ms = Duration::from_millis;
        let slice = Slice::new(ms(5));
        let slept = Instant::now();
        std::thread::sleep(ms(15));
        // A busy test machine can oversleep past the stretch, which counts
        if cfg!(unix) && slept.elapsed() < ms(5) * BUSY_STRETCH {
            assert!(!slice.over(), "waiting isn't running");
        }
        let t = Instant::now();
        while !slice.over() {
            assert!(t.elapsed() < Duration::from_secs(5), "running uses it up");
        }
        let slice = Slice::new(ms(5));
        std::thread::sleep(ms(45));
        assert!(slice.over(), "eight slices of waiting is too long");
        let mut slice = Slice::new(ms(5));
        slice.grant(ms(60));
        std::thread::sleep(ms(20));
        assert!(!slice.over(), "time granted back isn't the creation's");
    }
}
