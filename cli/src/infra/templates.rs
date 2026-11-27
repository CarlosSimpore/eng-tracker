use std::fmt::Write as _;

use crate::domain::roadmap::Session;

pub fn pseudocode_template(session: &Session) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# {} — {}\n", session.id, session.title);
    out.push_str("## Problème\n");
    out.push_str("<!-- Reformulez le problème, les entrées/sorties et les contraintes. -->\n\n");
    out.push_str("## Pseudo-code\n");
    out.push_str(
        "<!-- Écrivez votre algorithme ou architecture étape par étape avant de coder. -->\n\n",
    );
    out.push_str("## Invariants\n");
    out.push_str(
        "<!-- Quelles propriétés restent toujours vraies à chaque itération / appel ? -->\n\n",
    );
    out.push_str("## Complexité Temps/Espace\n");
    out.push_str(
        "<!-- Analysez le pire cas, le cas moyen et la mémoire auxiliaire (Big-O). -->\n\n",
    );
    out.push_str("## Cas limites\n");
    out.push_str(
        "<!-- Listez les cas limites (vide, taille 1, doublons, débordement, erreurs). -->\n",
    );
    out
}

pub fn rust_cargo_toml(session: &Session) -> String {
    format!(
        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        session.id
    )
}

pub fn rust_lib_rs(session: &Session) -> String {
    format!(
        "//! Lab {} : {}\n\npub fn solve() {{\n    todo!(\"Implémenter la solution de {}\")\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n\n    #[test]\n    fn proof_of_work_nominal() {{\n        solve();\n    }}\n}}\n",
        session.id, session.title, session.id
    )
}

pub fn python_solution_py(session: &Session) -> String {
    format!(
        "\"\"\"Lab {} : {}.\"\"\"\n\n\ndef solve() -> None:\n    raise NotImplementedError(\"Implémenter la solution de {}\")\n",
        session.id, session.title, session.id
    )
}

pub fn python_test_solution_py(session: &Session) -> String {
    format!(
        "\"\"\"Tests Proof-of-Work pour {}.\"\"\"\n\nfrom solution import solve\n\n\ndef test_proof_of_work_nominal() -> None:\n    solve()\n",
        session.id
    )
}

pub fn build_in_public_template(session: &Session) -> String {
    format!(
        "# Build in Public — {}\n\n## Accroche\n<!-- Quel problème concret avez-vous résolu cette semaine ? -->\n\n## Ce qui a été construit (faits)\n<!-- Appuyez-vous uniquement sur les résultats vérifiés du journal de la semaine. -->\n\n## Apprentissage clé\n<!-- Un point technique précis découvert ou confirmé pendant les labs. -->\n\n## Prochaine étape\n<!-- Ce que vous attaquez la semaine suivante. -->\n",
        session.id
    )
}

pub fn generic_markdown_template(session: &Session, filename: &str) -> String {
    format!(
        "# {} — {}\n\n## Objectif\n<!-- Complétez ce livrable pour la session {}. -->\n\n## Contenu\n<!-- Rédigez votre analyse factuelle ici. -->\n",
        filename, session.title, session.id
    )
}
