use clap::Parser;
use tracing_subscriber::EnvFilter;

use aegis_orchestrator::config::AegisConfig;
use aegis_orchestrator::lib_app::OrchestratorApp;
use aegis_orchestrator::server;

#[derive(Parser)]
#[command(
    name = "aegis-orchestrator",
    about = "Aegis Orchestrator - AI-powered security vulnerability remediation"
)]
struct Cli {
    /// Git repository URL to analyze and fix security vulnerabilities
    repo_url: Option<String>,

    /// Set the logging level
    #[arg(long, default_value = "info")]
    log_level: String,

    /// List supported vulnerability types and exit
    #[arg(long)]
    list_vulnerabilities: bool,

    /// Run analysis without creating pull requests
    #[arg(long)]
    dry_run: bool,

    /// Run as HTTP server
    #[arg(long)]
    server: bool,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // Load .env file
    let _ = dotenvy::dotenv();

    // Setup tracing
    let filter = EnvFilter::try_new(&cli.log_level).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = AegisConfig::from_env();
    let app = OrchestratorApp::new(config.clone());

    // Server mode
    if cli.server {
        let port: u16 = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(8080);

        println!("Aegis Orchestrator server starting on port {port}");

        let router = server::create_router(config);
        let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
            .await
            .expect("Failed to bind to port");

        axum::serve(listener, router).await.expect("Server failed");

        return;
    }

    // List vulnerabilities
    if cli.list_vulnerabilities {
        let vuln_info = app.list_supported_vulnerability_types();
        println!("Supported Vulnerability Types:");
        println!("{}", "=".repeat(50));

        for vuln in &vuln_info.supported_vulnerabilities {
            println!();
            println!("  {} ", vuln.vuln_type);
            println!("  CWE IDs: {}", vuln.cwe_ids.join(", "));
            println!("  Description: {}", vuln.description);
        }

        println!();
        println!("AI Models Used:");
        println!("{}", "=".repeat(20));
        println!(
            "  Vulnerability Scanner: {}",
            vuln_info.ai_models.vulnerability_scanner
        );
        println!(
            "  Security Researcher: {}",
            vuln_info.ai_models.security_researcher
        );
        println!("  Code Fixer: {}", vuln_info.ai_models.code_fixer);
        println!("  Code Reviewer: {}", vuln_info.ai_models.code_reviewer);
        return;
    }

    // Require repo_url
    let repo_url = match cli.repo_url {
        Some(url) => url,
        None => {
            eprintln!("Error: repo_url is required when not running in server mode");
            eprintln!("Usage: aegis-orchestrator <REPO_URL>");
            std::process::exit(1);
        }
    };

    tracing::info!("Starting Aegis Orchestrator security analysis");
    tracing::info!("Target repository: {}", repo_url);

    if cli.dry_run {
        tracing::info!("Running in dry-run mode - no pull requests will be created");
    }

    // Process the repository
    match app.process_repository(&repo_url).await {
        Ok(state) => {
            println!();
            println!("{}", "=".repeat(60));
            println!("AEGIS ORCHESTRATOR SECURITY ANALYSIS RESULTS");
            println!("{}", "=".repeat(60));
            println!("Status: SUCCESS");
            println!("Vulnerabilities Found: {}", state.vulnerabilities.len());
            println!("Fixes Applied: {}", state.reviewed_fixes.len());

            if let Some(pr_url) = &state.pull_request_url {
                println!("Pull Request: {pr_url}");
            }

            if let Some(report) = &state.summary_report {
                println!();
                println!("Summary Report:");
                println!("{report}");
            }

            println!();
            println!("{}", "=".repeat(60));
        }
        Err(e) => {
            eprintln!();
            eprintln!("{}", "=".repeat(60));
            eprintln!("AEGIS ORCHESTRATOR SECURITY ANALYSIS RESULTS");
            eprintln!("{}", "=".repeat(60));
            eprintln!("Status: ERROR");
            eprintln!("Error: {e}");
            eprintln!("{}", "=".repeat(60));
            std::process::exit(1);
        }
    }
}
