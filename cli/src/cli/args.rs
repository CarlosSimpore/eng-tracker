use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::domain::coach::CoachMode;

#[derive(Debug, Parser)]
#[command(
    name = "track",
    version,
    about = "CLI Proof-of-Work pour piloter eng-tracker (programme 12 semaines)"
)]
pub struct Cli {
    #[arg(
        long,
        global = true,
        env = "ENG_TRACKER_ROOT",
        help = "Racine du workspace eng-tracker"
    )]
    pub root: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(about = "Affiche la session courante et initialise son lab")]
    Today,

    #[command(about = "Vérifie les preuves (Proof-of-Work) d'une session")]
    Verify {
        #[arg(help = "Identifiant de session (par défaut : session courante)")]
        session_id: Option<String>,
    },

    #[command(about = "Affiche la progression globale, par pilier et le streak")]
    Status,

    #[command(about = "Lance ou prévisualise un coaching ciblé via agy")]
    Coach {
        #[arg(value_enum, help = "Mode de coaching")]
        mode: CoachModeArg,

        #[arg(
            long,
            help = "Affiche le prompt assemblé sur stdout sans invoquer le coach"
        )]
        dry_run: bool,

        #[arg(
            short = 'i',
            long,
            conflicts_with = "print",
            help = "Force le mode interactif"
        )]
        interactive: bool,

        #[arg(
            short = 'p',
            long,
            conflicts_with = "interactive",
            help = "Force le mode one-shot (non interactif)"
        )]
        print: bool,

        #[arg(long, help = "Désactive le rendu Markdown terminal (sortie brute)")]
        raw: bool,

        #[arg(
            long,
            help = "Identifiant de session cible (par défaut : session courante)"
        )]
        session: Option<String>,
    },

    #[command(about = "Relit localement la leçon enregistrée d'une session")]
    Read {
        #[arg(help = "Identifiant de session (par défaut : session courante)")]
        session_id: Option<String>,

        #[arg(long, help = "Affiche le Markdown brut sur stdout sans rendu ni pager")]
        raw: bool,

        #[arg(
            long,
            help = "Affiche le rendu terminal directement sans passer par less"
        )]
        no_pager: bool,
    },

    #[command(about = "Ouvre un dialogue interactif avec le tuteur sur la leçon enregistrée")]
    Ask {
        #[arg(help = "Identifiant de session (par défaut : session courante)")]
        session_id: Option<String>,

        #[arg(
            short = 'q',
            long,
            value_name = "TEXT",
            help = "Question initiale pour démarrer directement la discussion"
        )]
        question: Option<String>,

        #[arg(long, help = "Affiche le prompt assemblé sur stdout sans lancer agy")]
        dry_run: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CoachModeArg {
    Lesson,
    Quiz,
    Socratic,
    #[value(name = "review_solid")]
    ReviewSolid,
    #[value(name = "break_design")]
    BreakDesign,
}

impl From<CoachModeArg> for CoachMode {
    fn from(value: CoachModeArg) -> Self {
        match value {
            CoachModeArg::Lesson => Self::Lesson,
            CoachModeArg::Quiz => Self::Quiz,
            CoachModeArg::Socratic => Self::Socratic,
            CoachModeArg::ReviewSolid => Self::ReviewSolid,
            CoachModeArg::BreakDesign => Self::BreakDesign,
        }
    }
}
