mod accounts;
mod administration;
mod application;
mod attendant;
mod finance;
mod identity;
mod memberships;
mod modules;
mod plans;
mod portfolio;
mod template_studio;
mod transport;
mod wms;
fn main() {
    #[cfg(feature = "server")]
    {
        let mut db =
            numamatsu_core::runtime::database::Database::configured().unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
        numamatsu_core::module_registry::register(
            &mut db,
            &[
                numamatsu_portfolio::registration::manifest(),
                numamatsu_wms::registration::manifest(),
                numamatsu_finance::registration::manifest(),
                numamatsu_commercial_attendant::registration::manifest(),
            ],
        )
        .unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1)
        });
        // Preserve legacy prices before any catalog edit can discard old fields.
        numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap_or_else(
            |e| {
                eprintln!("{e}");
                std::process::exit(1)
            },
        );
        numamatsu_finance::infrastructure::Repository::configured().unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1)
        });
        if std::env::args().nth(1).as_deref() == Some("migrate") {
            numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap_or_else(
                |e| {
                    eprintln!("{e}");
                    std::process::exit(1)
                },
            );
            numamatsu_commercial_attendant::infrastructure::Repository::configured()
                .unwrap_or_else(|e| {
                    eprintln!("{e}");
                    std::process::exit(1)
                });
            numamatsu_wms::infrastructure::Repository::configured().unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            numamatsu_finance::infrastructure::Repository::configured().unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            println!("Migrações PostgreSQL aplicadas.");
            return;
        }
        if std::env::args().nth(1).as_deref() == Some("template-editor") {
            let username = std::env::args().nth(2).expect("Informe o usuário");
            let mut password = String::new();
            std::io::stdin()
                .read_line(&mut password)
                .expect("Informe a senha via stdin");
            numamatsu_core::identity::infrastructure::use_cases::provision_template_editor(
                &mut db,
                &username,
                password.trim_end_matches(['\r', '\n']),
            )
            .unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            let verified = (|| -> Result<(), String> {
                use numamatsu_core::{
                    authorization::application as access, identity::application as identity,
                };
                let token =
                    identity::login(&mut db, &username, password.trim_end_matches(['\r', '\n']))?;
                let session = identity::session(&db, &token)?;
                let restricted = session.template_editor
                    && !session.user.platform_admin
                    && session.accounts.is_empty()
                    && session.account_id.is_none()
                    && session.permissions.is_empty()
                    && access::templates(&session).is_ok()
                    && access::admin(&session).is_err();
                identity::logout(&mut db, &token)?;
                if !restricted {
                    return Err("Falha na validação do acesso restrito.".into());
                }
                Ok(())
            })();
            verified.unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            println!("Login validado: editor de templates; admin=false; contas=0; permissões da empresa=0.");
            return;
        }
        if std::env::args().nth(1).as_deref() == Some("local-admin") {
            numamatsu_core::identity::infrastructure::use_cases::provision_local_admin(&mut db)
                .unwrap_or_else(|e| {
                    eprintln!("{e}");
                    std::process::exit(1)
                });
            println!("Administrador local provisionado: usuário admin.");
            return;
        }
        if std::env::args().nth(1).as_deref() == Some("admin") {
            let email = std::env::args().nth(2).unwrap_or_else(|| {
                eprintln!("Uso: admin email [--reset]");
                std::process::exit(1)
            });
            let password = rpassword::prompt_password(
                "Senha (8–128 caracteres, maiúscula, número e símbolo): ",
            )
            .unwrap_or_else(|_| std::process::exit(1));
            let confirm = rpassword::prompt_password("Confirme a senha: ")
                .unwrap_or_else(|_| std::process::exit(1));
            if password != confirm {
                eprintln!("Senhas diferentes.");
                std::process::exit(1)
            }
            numamatsu_core::identity::application::provision_admin(
                &mut db,
                &email,
                &password,
                std::env::args().any(|a| a == "--reset"),
            )
            .unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            println!("Administrador provisionado.");
            return;
        }
        numamatsu_core::identity::infrastructure::use_cases::bootstrap_initial_admin(&mut db)
            .unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
    }
    #[cfg(feature = "server")]
    numamatsu_commercial_attendant::infrastructure::Repository::configured().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    #[cfg(feature = "server")]
    if let Err(error) = std::thread::Builder::new()
        .name("portfolio-image-optimizer".into())
        .spawn(|| {
            let result = numamatsu_portfolio::infrastructure::database::Repository::configured()
                .and_then(|repo| repo.optimize_existing_images());
            match result {
                Ok((optimized, failures)) if optimized > 0 || failures > 0 => {
                    eprintln!("Portfolio media optimization: {optimized} converted; {failures} pending retry.");
                }
                Ok(_) => {}
                Err(_) => eprintln!("Portfolio media optimization deferred until next startup/read."),
            }
        })
    {
        eprintln!("Portfolio media optimizer unavailable: {error}");
    }
    #[cfg(feature = "server")]
    wms::worker::start().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    #[cfg(feature = "server")]
    portfolio::domains::start_worker();
    #[cfg(feature = "server")]
    numamatsu_finance::inter::service::start_worker(finance::publication::enabled).unwrap_or_else(
        |e| {
            eprintln!("{e}");
            std::process::exit(1)
        },
    );
    #[cfg(feature = "server")]
    dioxus::server::serve(|| async {
        Ok(transport::gateway::protect(dioxus::server::router(
            application::App,
        )))
    });
    #[cfg(not(feature = "server"))]
    dioxus::launch(application::App);
}
