use anyhow::Context;
use cctk::{
    sctk::{
        self,
        output::{OutputHandler, OutputState},
        reexports::{calloop, calloop_wayland_source::WaylandSource},
        registry::{ProvidesRegistryState, RegistryState},
    },
    toplevel_info::{ToplevelInfoHandler, ToplevelInfoState},
    wayland_client::{globals::registry_queue_init, protocol::wl_output, Connection, QueueHandle},
    workspace::{WorkspaceHandler, WorkspaceState},
};
use clap::{command, CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use std::{
    os::{
        fd::{FromRawFd, RawFd},
        unix::net::UnixStream,
    },
    process::ExitCode,
};

#[derive(Subcommand, Debug, Clone)]
enum Command {
    #[command(subcommand)]
    Applications(ApplicationsCommand),
    #[command(subcommand)]
    Workspaces(WorkspacesCommand),
    #[command(subcommand)]
    Outputs(OutputsCommand),
    #[command(subcommand)]
    Registry(RegistryCommand),
}

#[derive(Subcommand, Debug, Clone)]
enum ApplicationsCommand {
    List,
}

#[derive(Parser, Debug, Clone)]
enum WorkspacesCommand {
    List,
}

#[derive(Parser, Debug, Clone)]
enum OutputsCommand {
    List,
}

#[derive(Parser, Debug, Clone)]
enum RegistryCommand {
    List,
}

#[derive(Parser, Debug)]
#[command(author,version,about,long_about=None)]
/// A CLI for COSMIC desktop's Wayland protocols.
struct Arguments {
    #[command(subcommand)]
    command: Command,
    /// Generate shell completions for the specified shell
    #[arg(short, long, id = "SHELL", value_enum)]
    generate_completions: Option<Shell>,
}

fn main() -> ExitCode {
    // Using try block to print error using Display instead of Debug.
    if let Err(e) = try_main() {
        println!("{e:?}");
        return ExitCode::FAILURE;
    };
    ExitCode::SUCCESS
}

// Main function is refactored here so that we can pretty print errors.
// Regular main function returns debug errors so not as friendly.
fn try_main() -> anyhow::Result<()> {
    let args = Arguments::parse();
    let Arguments {
        command,
        generate_completions,
    } = args;
    // We don't need configuration to setup oauth token or generate completions.
    if let Some(shell) = generate_completions {
        let mut cmd = Arguments::command();
        let bin_name = cmd.get_name().to_string();
        eprintln!("Generating completion file for {shell:?}");
        generate(shell, &mut cmd, bin_name, &mut std::io::stdout());
        // Done here if we got this command. No need to go further.
        return Ok(());
    };
    let state = get_state()?;
    match command {
        Command::Applications(cmd) => match cmd {
            ApplicationsCommand::List => println!("{:#?}", state.toplevel_info_state),
        },
        Command::Workspaces(cmd) => match cmd {
            WorkspacesCommand::List => println!("{:#?}", state.workspace_state),
        },
        Command::Outputs(cmd) => match cmd {
            OutputsCommand::List => println!("{:#?}", state.output_state),
        },
        Command::Registry(cmd) => match cmd {
            RegistryCommand::List => println!("{:#?}", state.registry_state),
        },
    }
    Ok(())
}

pub fn get_state() -> anyhow::Result<State> {
    let socket = std::env::var("X_PRIVILEGED_WAYLAND_SOCKET")
        .ok()
        .and_then(|fd| {
            fd.parse::<RawFd>()
                .ok()
                .map(|fd| unsafe { UnixStream::from_raw_fd(fd) })
        });

    let conn = if let Some(socket) = socket {
        Connection::from_socket(socket)
    } else {
        Connection::connect_to_env()
    }
    .context("ENV variable WAYLAND_DISPLAY is missing")?;
    let event_loop = calloop::EventLoop::<State>::try_new().unwrap();
    let loop_handle = event_loop.handle();
    let (globals, event_queue) = registry_queue_init(&conn).unwrap();
    let qhandle = event_queue.handle();

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle)
        .unwrap();

    let registry_state = RegistryState::new(&globals);
    let state = State {
        // Must be before `WorkspaceState`
        output_state: OutputState::new(&globals, &qhandle),
        workspace_state: WorkspaceState::new(&registry_state, &qhandle),
        toplevel_info_state: ToplevelInfoState::new(&registry_state, &qhandle),
        registry_state,
    };
    Ok(state)
}

#[derive(Debug)]
pub struct State {
    output_state: OutputState,
    registry_state: RegistryState,
    workspace_state: WorkspaceState,
    toplevel_info_state: ToplevelInfoState,
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    sctk::registry_handlers![OutputState,];
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
}

impl WorkspaceHandler for State {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspace_state
    }
    fn done(&mut self) {}
}

impl ToplevelInfoHandler for State {
    fn toplevel_info_state(&mut self) -> &mut cctk::toplevel_info::ToplevelInfoState {
        &mut self.toplevel_info_state
    }
    fn new_toplevel(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        toplevel: &cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    ) {
    }
    fn update_toplevel(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        toplevel: &cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    ) {
    }
    fn toplevel_closed(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        toplevel: &cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    ) {
    }
}

cctk::delegate_toplevel_info!(State);
cctk::delegate_workspace!(State);
sctk::delegate_output!(State);
sctk::delegate_registry!(State);
