//! VantaDB CLI binary — thin entry point.
//! Handlers live in `vantadb::cli_handlers` for testability.

use anyhow::Context as _;
use clap::CommandFactory as _;
use clap::FromArgMatches as _;

use vantadb::cli::{Cli, Commands, ExportFormat};
use vantadb::cli_handlers;
use vantadb::config::LogFormat;
use vantadb::console;

#[cfg(all(feature = "jemalloc", not(target_os = "windows")))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(all(
    feature = "custom-allocator",
    any(not(feature = "jemalloc"), target_os = "windows")
))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

// ERR-CORE-02: bin → anyhow con `.context()` (cadena humana en stderr).
// La lib nunca usa anyhow; solo este bin. `?` sobre los handlers convierte
// `Error` (Error + Send + Sync + 'static) vía el `From` genérico de anyhow.
/// Build identity written by `build.rs`: `<version> (commit <sha>, worktree <state>)`.
///
/// Included only by this binary target on purpose. A `cargo:rustc-env` in the
/// root package would invalidate the 200k-LOC engine on every commit (FIND-98);
/// an OUT_DIR file only lands in this target's dep-info, so a commit costs one
/// relink of `vanta-cli`.
const BUILD_VERSION: &str = include_str!(concat!(env!("OUT_DIR"), "/build_version.txt"));

fn main() -> anyhow::Result<()> {
    // Dynamic completions (clap_complete `CompleteEnv`): when the shell
    // integration sets COMPLETE=<shell>, this writes the registration script or
    // answers a completion request and exits. It MUST run before any stdout
    // write and before argument parsing (clap documents both requirements).
    // Static scripts remain available via `vanta-cli completions --shell` and
    // build.rs; the two paths are complementary, not alternatives.
    clap_complete::CompleteEnv::with_factory(Cli::command).complete();

    // FIND-98: `--version`/`-V` must say which commit the running artifact came
    // from — `vanta-cli 0.9.0` alone cannot distinguish a stale install. The
    // `vanta-cli <version>` prefix stays (scripts/verify-release.ps1 matches it).
    let args = Cli::from_arg_matches(&Cli::command().version(BUILD_VERSION).get_matches())?;

    run(args).context("vanta-cli: command failed")
}

fn run(args: Cli) -> anyhow::Result<()> {
    if args.json {
        std::env::set_var("VANTADB_QUIET", "1");
    }

    if args.verbose {
        console::init_logging(LogFormat::Full);
    }

    match args.command {
        Commands::Put {
            namespace,
            key,
            payload,
            vector,
            metadata,
            attest,
            out,
        } => {
            if attest {
                cli_handlers::cmd_put_certified(
                    &args.db,
                    &namespace,
                    &key,
                    &payload,
                    vector.as_deref(),
                    metadata.as_deref(),
                    out.as_deref(),
                    args.verbose,
                    args.json,
                )?
            } else {
                cli_handlers::cmd_put(
                    &args.db,
                    &namespace,
                    &key,
                    &payload,
                    vector.as_deref(),
                    metadata.as_deref(),
                    args.verbose,
                    args.json,
                )?
            }
        }

        Commands::Get { namespace, key } => {
            cli_handlers::cmd_get(&args.db, &namespace, &key, args.verbose, args.json)?
        }

        Commands::List { namespace, limit } => {
            cli_handlers::cmd_list(&args.db, &namespace, limit, args.verbose, args.json)?
        }

        Commands::RebuildIndex => {
            cli_handlers::cmd_rebuild_index(&args.db, args.verbose, args.json)?
        }

        Commands::AuditIndex { namespace, deep } => {
            cli_handlers::cmd_audit_index(&args.db, namespace.as_deref(), args.json, deep)?
        }

        Commands::RepairTextIndex => cli_handlers::cmd_repair_text_index(&args.db, args.json)?,

        Commands::Export {
            namespace,
            out,
            format,
        } => match format {
            ExportFormat::Jsonl => {
                cli_handlers::cmd_export(&args.db, namespace.as_deref(), &out, args.json)?
            }
            ExportFormat::Md => {
                cli_handlers::cmd_export_md(&args.db, namespace.as_deref(), &out, args.json)?
            }
        },

        Commands::Import { input } => {
            cli_handlers::cmd_import(&args.db, &input, args.verbose, args.json)?
        }

        Commands::Query { query, limit } => {
            cli_handlers::cmd_query(&args.db, &query, limit, args.verbose, args.json)?
        }

        Commands::Search {
            namespace,
            query,
            query_flag,
            query_vector,
            limit,
        } => {
            // Clap requires one of the two (`required_unless_present`); keep a
            // defensive error so the binary never panics on the None case.
            let query = query.or(query_flag).ok_or_else(|| {
                anyhow::anyhow!("a query is required: pass it as <QUERY> or --query")
            })?;
            cli_handlers::cmd_search(
                &args.db,
                &namespace,
                &query,
                query_vector.as_deref(),
                limit,
                args.json,
            )?
        }

        Commands::Delete {
            namespace,
            key,
            attest,
            out,
        } => {
            if attest {
                cli_handlers::cmd_delete_certified(
                    &args.db,
                    &namespace,
                    &key,
                    out.as_deref(),
                    args.verbose,
                    args.json,
                )?
            } else {
                cli_handlers::cmd_delete(&args.db, &namespace, &key, args.verbose, args.json)?
            }
        }

        Commands::Certificate(cmd) => match cmd {
            vantadb::cli::CertificateCommand::Verify { file } => {
                let code = cli_handlers::cmd_certificate_verify(&args.db, &file, args.json)?;
                if code != 0 {
                    std::process::exit(code);
                }
            }
        },

        Commands::Audit(cmd) => match cmd {
            vantadb::cli::AuditCommand::Verify { path } => {
                let code = cli_handlers::cmd_audit_verify(&path, args.json)?;
                if code != 0 {
                    std::process::exit(code);
                }
            }
        },

        Commands::DeleteByFilter { namespace, filter } => cli_handlers::cmd_delete_by_filter(
            &args.db,
            &namespace,
            &filter,
            args.verbose,
            args.json,
        )?,

        Commands::Count { namespace, filter } => cli_handlers::cmd_count(
            &args.db,
            &namespace,
            filter.as_deref(),
            args.json,
            args.verbose,
        )?,

        Commands::SimilarToKey {
            namespace,
            key,
            limit,
        } => cli_handlers::cmd_similar_to_key(&args.db, &namespace, &key, limit, args.json)?,

        Commands::SearchMulti {
            namespaces,
            query,
            query_flag,
            query_vector,
            limit,
        } => cli_handlers::search::cmd_search_multi(
            &args.db,
            &namespaces,
            query.or(query_flag).as_deref(),
            query_vector.as_deref(),
            limit,
            args.json,
        )?,

        Commands::SearchAll {
            query,
            query_flag,
            query_vector,
            limit,
        } => cli_handlers::search::cmd_search_all(
            &args.db,
            query.or(query_flag).as_deref(),
            query_vector.as_deref(),
            limit,
            args.json,
        )?,

        Commands::Namespace(cmd) => match cmd {
            vantadb::cli::NamespaceCommand::List => {
                cli_handlers::cmd_namespace_list(&args.db, args.json)?
            }
            vantadb::cli::NamespaceCommand::Info { namespace } => {
                cli_handlers::cmd_namespace_info(&args.db, &namespace, args.json)?
            }
        },

        // FIND-237: positional TARGET wins; the global `--db` is the fallback
        // when the positional is omitted (e.g. `migrate check --db <db>`).
        Commands::Migrate(cmd) => match cmd {
            vantadb::cli::MigrateCommand::Plan { target } => {
                let target = target.as_deref().unwrap_or(&args.db);
                cli_handlers::cmd_migrate_plan(target, args.verbose, args.json)?
            }
            vantadb::cli::MigrateCommand::Run {
                target,
                format,
                dry_run,
                force,
            } => {
                let target = target.as_deref().unwrap_or(&args.db);
                cli_handlers::cmd_migrate(target, &format, dry_run, force, args.verbose, args.json)?
            }
            vantadb::cli::MigrateCommand::Check { target } => {
                let target = target.as_deref().unwrap_or(&args.db);
                cli_handlers::cmd_migrate_check(target, args.verbose, args.json)?
            }
        },

        Commands::Status => cli_handlers::cmd_status(&args.db, args.verbose, args.json)?,

        Commands::Backup { out } => {
            cli_handlers::cmd_backup(&args.db, out.as_deref(), args.verbose, args.json)?
        }

        Commands::Restore {
            input,
            force,
            rebuild,
            dry_run,
        } => cli_handlers::cmd_restore(
            &args.db,
            &input,
            cli_handlers::RestoreOptions {
                overwrite: if force {
                    cli_handlers::OverwritePolicy::Overwrite
                } else {
                    cli_handlers::OverwritePolicy::FailIfExists
                },
                rebuild: if rebuild {
                    cli_handlers::IndexRebuild::Yes
                } else {
                    cli_handlers::IndexRebuild::No
                },
                mode: if dry_run {
                    cli_handlers::RestoreMode::DryRun
                } else {
                    cli_handlers::RestoreMode::Apply
                },
                verbose: cli_handlers::Verbosity::from_flag(args.verbose),
            },
            args.json,
        )?,

        Commands::Doctor { fix, force } => {
            let mode = if force {
                cli_handlers::DoctorFix::Apply
            } else if fix {
                cli_handlers::DoctorFix::DryRun
            } else {
                cli_handlers::DoctorFix::Off
            };
            cli_handlers::cmd_doctor(
                &args.db,
                cli_handlers::DoctorOptions {
                    fix: mode,
                    verbose: cli_handlers::Verbosity::from_flag(args.verbose),
                },
                args.json,
            )?
        }

        Commands::Inspect { namespace, key } => {
            cli_handlers::cmd_inspect(&args.db, &namespace, &key, args.verbose, args.json)?
        }

        Commands::Stats => cli_handlers::cmd_stats(&args.db, args.json, args.verbose)?,

        Commands::SupportBundle { out } => {
            cli_handlers::cmd_support_bundle(&args.db, out.as_deref(), args.json)?
        }

        Commands::Snapshot(cmd) => match cmd {
            vantadb::cli::SnapshotCommand::Create { name } => {
                cli_handlers::cmd_snapshot_create(&args.db, &name, args.verbose, args.json)?
            }
            vantadb::cli::SnapshotCommand::List => {
                cli_handlers::cmd_snapshot_list(&args.db, args.json)?
            }
        },

        Commands::Wal(cmd) => match cmd {
            vantadb::cli::WalCommand::Compact => {
                cli_handlers::cmd_wal_compact(&args.db, args.json)?
            }
            vantadb::cli::WalCommand::Vacuum => cli_handlers::cmd_wal_vacuum(&args.db, args.json)?,
            vantadb::cli::WalCommand::Salvage { dry_run } => {
                cli_handlers::cmd_wal_salvage(&args.db, dry_run, args.json)?
            }
        },

        Commands::Encryption(cmd) => match cmd {
            vantadb::cli::EncryptionCommand::Rotate {
                new_key_file,
                new_key_stdin,
            } => cli_handlers::cmd_encryption_rotate(
                &args.db,
                new_key_file.as_deref(),
                new_key_stdin,
                args.json,
            )?,
            vantadb::cli::EncryptionCommand::VerifyKey {
                key_file,
                key_stdin,
            } => cli_handlers::cmd_encryption_verify_key(
                &args.db,
                key_file.as_deref(),
                key_stdin,
                args.json,
            )?,
        },

        Commands::Verify => {
            let code = cli_handlers::cmd_verify(&args.db, args.json)?;
            if code != 0 {
                std::process::exit(code);
            }
        }

        Commands::Completions { shell } => cli_handlers::cmd_completions(shell),

        Commands::McpCall {
            tool,
            args: tool_args,
            timeout_secs,
        } => {
            let code = cli_handlers::cmd_mcp_call(&args.db, &tool, &tool_args, timeout_secs)?;
            if code != 0 {
                std::process::exit(code);
            }
        }

        Commands::Server {
            http,
            mcp,
            port,
            host,
            require_auth,
            allow_insecure,
            dashboard_dir,
        } => cli_handlers::cmd_server(
            &args.db,
            http,
            mcp,
            port,
            host,
            require_auth,
            allow_insecure,
            dashboard_dir,
            args.memory_limit.as_deref(),
            args.verbose,
        )?,

        #[cfg(feature = "tui")]
        Commands::Tui => {
            let engine = std::sync::Arc::new(cli_handlers::open_database(&args.db, true)?);
            vantadb::tui::run_tui(engine)?
        }

        Commands::Config(cmd) => match cmd {
            vantadb::cli::ConfigCommand::Show { reveal_secrets } => {
                cli_handlers::cmd_config_show(&args.db, reveal_secrets, args.json)?
            }
            vantadb::cli::ConfigCommand::Set { key, value, global } => {
                cli_handlers::cmd_config_set(&key, &value, global, args.json)?
            }
            vantadb::cli::ConfigCommand::Init { force } => {
                cli_handlers::cmd_config_init(force, args.json)?
            }
            vantadb::cli::ConfigCommand::Doctor => {
                cli_handlers::cmd_config_doctor(&args.db, args.json)?
            }
        },

        Commands::Mcp(cmd) => match cmd {
            vantadb::cli::McpCommand::Init {
                client,
                profile,
                config_path,
                dry_run,
            } => cli_handlers::cmd_mcp_init(
                &args.db,
                &client,
                &profile,
                config_path.as_deref(),
                dry_run,
                args.json,
            )?,
            vantadb::cli::McpCommand::Remove {
                client,
                config_path,
                dry_run,
            } => cli_handlers::cmd_mcp_remove(
                client.as_deref(),
                config_path.as_deref(),
                dry_run,
                args.json,
            )?,
            vantadb::cli::McpCommand::List {
                client,
                config_path,
            } => cli_handlers::cmd_mcp_list(client.as_deref(), config_path.as_deref(), args.json)?,
        },
    }

    Ok(())
}
