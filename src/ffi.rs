//! The only `unsafe` code of the plugin: commands that menus add while the server runs. The
//! SDK registers commands in `load` only, before the menus are read, so this talks to the
//! server's interface below it.
#![allow(unsafe_code)]

use std::collections::BTreeSet;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use soulshale_plugin::abi::commands::{
    CommandArg, CommandInvocation, CommandNode, CommandSpec, arg, node, node_index, sender,
};
use soulshale_plugin::abi::{self, Ctx, Items, Status, Str, status};
use soulshale_plugin::{Result, Uuid, World, WorldHandle, raw};

use crate::state::lock;

/// Called with the player (`None` for the console and others), the name of the command and
/// what was typed behind it.
pub type Handler = Box<dyn Fn(Option<Uuid>, &str, &str) + Send + Sync>;

static HANDLER: RwLock<Option<Arc<Handler>>> = RwLock::new(None);
/// The names of all commands ever added; a command's number in the server is its place here
/// plus one.
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Sets what the commands do, `None` for nothing. The server may stop the plugin and start it
/// again without loading the library anew, when it sleeps.
pub fn on_command(handler: Option<Handler>) {
    *HANDLER.write().unwrap_or_else(PoisonError::into_inner) = handler.map(Arc::new);
}

/// Adds the command `/<name>`, for players with `permission` when it is not empty.
pub fn add_command(name: &str, permission: &str, has_args: bool) -> Result<()> {
    let number = {
        let mut names = lock(&NAMES);
        let place = names.iter().position(|n| n == name).unwrap_or_else(|| {
            names.push(name.to_owned());
            names.len() - 1
        });
        u32::try_from(place + 1).unwrap_or(0)
    };
    let word = CommandNode {
        parent: node_index::ROOT,
        kind: node::LITERAL,
        name: Str::new(name),
        arg_type: arg::BOOL,
        has_min: 0,
        min: 0.0,
        has_max: 0,
        max: 0.0,
        level: 0,
        permission: Str::new(permission),
        executes: number,
        suggests: 0,
    };
    let args = CommandNode {
        parent: 0,
        kind: node::ARGUMENT,
        name: Str::new("args"),
        arg_type: arg::GREEDY_STRING,
        permission: Str::EMPTY,
        ..word
    };
    let nodes = [word, args];
    let used = nodes.get(..if has_args { 2 } else { 1 }).unwrap_or(&nodes);
    let spec = CommandSpec {
        size: abi::size_of::<CommandSpec>(),
        nodes: Items::new(used),
        execute,
        suggest: None,
        user: std::ptr::null_mut(),
        flags: 0,
        registries: Items::new(&[]),
    };
    // SAFETY: the nodes and texts live until the call returns, `execute` as long as the
    // library is loaded, and no user data is passed.
    unsafe { raw::commands::add(&spec) }
}

unsafe extern "C" fn execute(
    _user: *mut c_void,
    _ctx: Ctx,
    invocation: *const CommandInvocation,
    result: *mut i32,
) -> Status {
    // A panic must not cross into the server.
    let run = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the server passes records that are valid for the call, as its interface says.
        let (invocation, result) = unsafe { (invocation.as_ref(), result.as_mut()) };
        let (Some(invocation), Some(result)) = (invocation, result) else {
            return status::INVALID_ARGUMENT;
        };
        // SAFETY: as above; the sender's kind and entity exist since the first version.
        let player = unsafe { invocation.sender.as_ref() }
            .filter(|s| s.kind == sender::PLAYER)
            .map(|s| s.entity);
        let args = invocation.args;
        let typed = if args.len == 0 {
            None
        } else {
            // SAFETY: the array has an element, whose first field is its size: it is read as a
            // whole only when it is as large as the record here. Its texts are valid for the
            // call. There is one argument at most, so the distance between records does not
            // matter.
            unsafe {
                let size = args.ptr.cast::<u32>().read() as usize;
                (size >= size_of::<CommandArg>())
                    .then(|| (*args.ptr).text.to_str())
                    .flatten()
            }
        };
        let name = usize::try_from(invocation.command)
            .ok()
            .and_then(|n| lock(&NAMES).get(n.checked_sub(1)?).cloned());
        let handler = HANDLER
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match (handler, name) {
            (Some(handler), Some(name)) => {
                handler(player, &name, typed.unwrap_or_default());
                *result = 1;
                status::OK
            }
            _ => status::NOT_FOUND,
        }
    }));
    run.unwrap_or(status::PANICKED)
}

/// The names of the server's own commands.
pub fn server_commands() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let _ = raw::commands::server_commands(&mut |command| {
        // SAFETY: the record and its texts are valid during this call.
        names.extend(unsafe { command.name.to_str() }.map(str::to_owned));
    });
    names
}

/// The folder name of a world, `world` for the default overworld.
pub fn world_folder(world: WorldHandle) -> Option<String> {
    let mut folder = None;
    World(world)
        .info(|info| {
            // SAFETY: the record and its texts are valid during this call.
            folder = unsafe { info.folder.to_str() }.map(str::to_owned);
        })
        .ok()?;
    folder
}
