//! Fusion des règles bundled + utilisateur par id d'écosystème (docs/05-moteur-regles.md §6) :
//! l'utilisateur écrase le bundled si même id, sinon s'ajoute.

use std::collections::HashMap;

use wg_domain::rules::EcosystemRule;

pub fn merge(bundled: Vec<EcosystemRule>, user: Vec<EcosystemRule>) -> Vec<EcosystemRule> {
    let mut by_id: HashMap<String, EcosystemRule> = bundled
        .into_iter()
        .map(|rule| (rule.ecosystem.id.clone(), rule))
        .collect();

    for rule in user {
        by_id.insert(rule.ecosystem.id.clone(), rule);
    }

    by_id.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wg_domain::rules::{EcosystemDescriptor, TriggerFile};

    fn rule(id: &str, name: &str) -> EcosystemRule {
        EcosystemRule {
            ecosystem: EcosystemDescriptor {
                id: id.to_string(),
                name: name.to_string(),
                version: 1,
            },
            triggers: vec![TriggerFile {
                file: "trigger.txt".into(),
            }],
            targets: vec![],
        }
    }

    #[test]
    fn user_rule_overrides_bundled_rule_with_the_same_id() {
        let bundled = vec![rule("nodejs", "bundled name")];
        let user = vec![rule("nodejs", "user override")];

        let merged = merge(bundled, user);

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].ecosystem.name, "user override");
    }

    #[test]
    fn user_rule_with_a_new_id_is_added_alongside_bundled() {
        let bundled = vec![rule("nodejs", "Node.js")];
        let user = vec![rule("my_custom_stack", "Custom")];

        let merged = merge(bundled, user);

        assert_eq!(merged.len(), 2);
    }
}
