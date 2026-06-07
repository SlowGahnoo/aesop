use crate::vm::types::*;
use crate::vm::vm::RuntimeError;
use crate::vm::world::WorldState;

#[derive(Debug)]
pub struct GreekEngine;

impl GreekEngine {
    pub fn render_article(
        &self,
        world: &WorldState,
        obj_id: ObjectId,
        case: Case,
    ) -> Result<String, RuntimeError> {
        let obj = world
            .image
            .objects
            .get(&obj_id)
            .ok_or(RuntimeError::NonExistentObject(obj_id))?;
        Ok(get_article(&obj.gender, &case, "", false).to_string())
    }
    pub fn render_name(
        &self,
        world: &WorldState,
        obj_id: ObjectId,
        case: Case,
    ) -> Result<String, RuntimeError> {
        let obj = world
            .image
            .objects
            .get(&obj_id)
            .ok_or(RuntimeError::NonExistentObject(obj_id))?;
        let is_plural_case = matches!(
            case,
            Case::PluralNominative
                | Case::PluralGenitive
                | Case::PluralAccusative
                | Case::PluralVocative
        );
        let name_str_id = if is_plural_case {
            obj.names_plural.get(&case)
        } else {
            obj.names.get(&case)
        };

        if let Some(&str_id) = name_str_id {
            Ok(world
                .image
                .string_table
                .get(str_id.0 as usize)
                .cloned()
                .unwrap_or_default())
        } else {
            Ok(String::new())
        }
    }
    pub fn render_preposition(
        &self,
        world: &WorldState,
        obj_id: ObjectId,
        case: Case,
    ) -> Result<String, RuntimeError> {
        let obj = world
            .image
            .objects
            .get(&obj_id)
            .ok_or(RuntimeError::NonExistentObject(obj_id))?;

        let is_plural_case = matches!(
            case,
            Case::PluralNominative | Case::PluralAccusative | Case::PluralGenitive | Case::Vocative
        );

        let noun = if is_plural_case {
            obj.names_plural
                .get(&case)
                .map(|&id| world.get_text(id))
                .unwrap_or("")
        } else {
            obj.names
                .get(&case)
                .map(|&id| world.get_text(id))
                .unwrap_or("")
        };

        // Returns the preposition string safely
        Ok(get_prep_article(&obj.gender, &case, noun))
    }

    pub fn print_resolved_noun(
        &mut self,
        world: &WorldState,
        buffer: &mut String,
        obj_id: ObjectId,
        case: Case,
        adj_id: Option<AdjectiveId>,
        capitalize: bool,
    ) {
        let mut words = Vec::new();
        if let Ok(article) = self.render_article(world, obj_id, case) {
            if !article.is_empty() {
                words.push(article);
            }
        }
        if let Some(aid) = adj_id {
            if let Some(adj) = world.image.adjectives.get(&aid) {
                if let Some(obj) = world.image.objects.get(&obj_id) {
                    words.push(adj.decline(&obj.gender, &case));
                }
            }
        }
        if let Ok(name) = self.render_name(world, obj_id, case) {
            if !name.is_empty() {
                words.push(name);
            }
        }
        let complete_phrase = words.join(" ");
        if capitalize {
            buffer.push_str(&capitalise_first(&complete_phrase));
        } else {
            buffer.push_str(&complete_phrase);
        }
    }
}

pub fn should_keep_n(next_word: &str) -> bool {
    let normalized = next_word.to_lowercase();
    // Validate leading Greek consonant digraphs
    if normalized.starts_with("μπ")
        || normalized.starts_with("ντ")
        || normalized.starts_with("γκ")
        || normalized.starts_with("τσ")
        || normalized.starts_with("τζ")
    {
        return true;
    }

    let first_char = next_word.chars().next().unwrap_or(' ');
    match first_char {
        'α' | 'ε' | 'η' | 'ι' | 'ο' | 'υ' | 'ω' | 'ά' | 'έ' | 'ή' | 'ί' | 'ό' | 'ύ' | 'ώ' | 'κ'
        | 'π' | 'τ' | 'ξ' | 'ψ' => true,
        _ => false,
    }
}

pub fn strip_accents(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'ά' | 'α' => 'α',
            'έ' | 'ε' => 'ε',
            'ή' | 'η' => 'η',
            'ί' | 'ι' | 'ϊ' | 'ΐ' => 'ι',
            'ό' | 'ο' => 'ο',
            'ύ' | 'υ' | 'ϋ' | 'ΰ' => 'υ',
            'ώ' | 'ω' => 'ω',
            _ => c,
        })
        .collect()
}

pub fn capitalise_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
pub fn get_article(gender: &Gender, case: &Case, next_word: &str, is_start: bool) -> String {
    let art = match (case, gender) {
        // --- SINGULAR ---
        (Case::Nominative, Gender::Masculine) => "ο",
        (Case::Nominative, Gender::Feminine) => "η",
        (Case::Nominative, Gender::Neuter) => "το",

        (Case::Accusative, Gender::Masculine) => {
            "τον"
        }
        (Case::Accusative, Gender::Feminine) => {
            if should_keep_n(next_word) {
                "την"
            } else {
                "τη"
            }
        }
        (Case::Accusative, Gender::Neuter) => "το",

        (Case::Genitive, Gender::Masculine) => "του",
        (Case::Genitive, Gender::Feminine) => "της",
        (Case::Genitive, Gender::Neuter) => "του",

        // --- PLURAL ---
        (Case::PluralNominative, Gender::Masculine | Gender::Feminine) => "οι",
        (Case::PluralNominative, Gender::Neuter) => "τα",

        (Case::PluralAccusative, Gender::Masculine) => "τους",
        (Case::PluralAccusative, Gender::Feminine) => "τις",
        (Case::PluralAccusative, Gender::Neuter) => "τα",

        (Case::PluralGenitive, _) => "των", // Same for all!

        (Case::Vocative, _) => "",
        (Case::PluralVocative, _) => "",
    };
    if is_start {
        capitalise_first(art)
    } else {
        art.to_string()
    }
}
pub fn get_prep_article(gender: &Gender, case: &Case, next_word: &str) -> String {
    match (case, gender) {
        (Case::Accusative, Gender::Masculine) => {
            if should_keep_n(next_word) {
                "στον ".to_string()
            } else {
                "στο ".to_string()
            }
        }
        (Case::Accusative, Gender::Feminine) => {
            if should_keep_n(next_word) {
                "στην ".to_string()
            } else {
                "στη ".to_string()
            }
        }
        (Case::Accusative, Gender::Neuter) => "στο ".to_string(),
        _ => "σε ".to_string(),
    }
}
