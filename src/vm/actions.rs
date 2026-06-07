use crate::vm::grammar::*;
use crate::vm::types::*;
use crate::vm::vm::*;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use std::usize;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomVerbStrings {
    pub infinitive: String,
    pub singular_present: String,
    pub plural_present: String,
}

#[derive(Debug)]
pub struct ActionRegistry {
    pub custom_verbs: HashMap<VerbId, CustomVerbStrings>,
}

impl ActionRegistry {
    pub fn new() -> Self {
        Self {
            custom_verbs: HashMap::new(),
        }
    }

    pub fn register(&mut self, id: VerbId, strings: CustomVerbStrings) {
        self.custom_verbs.insert(id, strings);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionType {
    Look,
    Take,
    Open,
    Drop,
    Inventory,
    Put,
    Unlock,
    Go,
    Talk,
    SystemTick, // pseudo-action for background loops
    Custom(VerbId),
}

impl From<VerbId> for ActionType {
    fn from(id: VerbId) -> Self {
        match id.0 {
            0 => ActionType::Look,
            1 => ActionType::Take,
            2 => ActionType::Open,
            3 => ActionType::Drop,
            4 => ActionType::Inventory,
            5 => ActionType::Put,
            6 => ActionType::Unlock,
            7 => ActionType::Go,
            8 => ActionType::Talk,
            9 => ActionType::SystemTick,
            _ => ActionType::Custom(id),
        }
    }
}

impl From<ActionType> for VerbId {
    fn from(action: ActionType) -> Self {
        match action {
            ActionType::Look => VerbId(0),
            ActionType::Take => VerbId(1),
            ActionType::Open => VerbId(2),
            ActionType::Drop => VerbId(3),
            ActionType::Inventory => VerbId(4),
            ActionType::Put => VerbId(5),
            ActionType::Unlock => VerbId(6),
            ActionType::Go => VerbId(7),
            ActionType::Talk => VerbId(8),
            ActionType::SystemTick => VerbId(9),
            ActionType::Custom(id) => id,
        }
    }
}

impl ActionType {
    pub fn to_infinitive<'a>(&'a self, registry: &'a ActionRegistry) -> &'a str {
        match self {
            ActionType::Look => "δείτε",
            ActionType::Take => "πάρετε",
            ActionType::Open => "ανοίξετε",
            ActionType::Drop => "αφήσετε",
            ActionType::Inventory => "δείτε στα πράγματά σας",
            ActionType::Put => "βάλετε",
            ActionType::Unlock => "ξεκλειδώσετε",
            ActionType::Go => "πάτε",
            ActionType::Talk => "μιλήσετε",
            ActionType::SystemTick => "",
            ActionType::Custom(id) => registry
                .custom_verbs
                .get(id)
                .map(|s| s.infinitive.as_str())
                .unwrap_or("κάνετε"),
        }
    }
    pub fn conjugate<'a>(&'a self, persona: &Persona, registry: &'a ActionRegistry) -> &'a str {
        match (self, persona) {
            (ActionType::Look, Persona::Singular) => "βλέπεις",
            (ActionType::Look, Persona::Plural) => "βλέπετε",

            (ActionType::Take, Persona::Singular) => "παίρνεις",
            (ActionType::Take, Persona::Plural) => "παίρνετε",

            (ActionType::Open, Persona::Singular) => "ανοίγεις",
            (ActionType::Open, Persona::Plural) => "ανοίγετε",

            (ActionType::Drop, Persona::Singular) => "αφήνεις",
            (ActionType::Drop, Persona::Plural) => "αφήνετε",

            (ActionType::Unlock, Persona::Singular) => "ξεκλειδώνεις",
            (ActionType::Unlock, Persona::Plural) => "ξεκλειδώνετε",

            (ActionType::Put, Persona::Singular) => "βάζεις",
            (ActionType::Put, Persona::Plural) => "βάζετε",

            (ActionType::Go, Persona::Singular) => "πηγαίνεις",
            (ActionType::Go, Persona::Plural) => "πηγαίνετε",
            (ActionType::Talk, Persona::Singular) => "μιλάς",
            (ActionType::Talk, Persona::Plural) => "μιλάτε",

            (ActionType::Custom(id), p) => {
                if let Some(strings) = registry.custom_verbs.get(id) {
                    match p {
                        Persona::Singular => &strings.singular_present,
                        Persona::Plural => &strings.plural_present,
                    }
                } else {
                    match p {
                        Persona::Singular => "κάνεις",
                        Persona::Plural => "κάνετε",
                    }
                }
            }
            _ => "κάνετε",
        }
    }
}

impl<'b, 'a> VM<'b, 'a> {
    pub fn action_go(&mut self, dir: Direction) {
        let Some(room_id) = self.get_obj_prop(PLAYER_ID, Property::Location) else {
            self.emit_output("Βρίσκεσαι στο πουθενά.\n");
            return;
        };
        let dir_prop_id = dir.to_property_id().unwrap();
        let Some(exit_target) = self.get_obj_prop(room_id, dir_prop_id) else {
            self.emit_output("Δεν υπάρχει έξοδος προς τα εκεί.\n");
            return;
        };

        if self.is_truthy(exit_target, Property::IsOpenable) {
            // Check if it's a door
            if !self.is_container_open(exit_target) {
                self.emit_output(&format!(
                    "(Πρώτα {} ",
                    ActionType::Open.conjugate(&self.persona, &self.registry)
                ));
                let _ = self.print_resolved_noun(
                    exit_target,
                    Case::Nominative,
                    self.get_adj_id(exit_target),
                    false,
                );
                self.emit_output(")\n");
                self.action_open(vec![exit_target], false);
                if !self.is_container_open(exit_target) {
                    return;
                }
            }
        }

        let dest_id = if self.is_truthy(exit_target, Property::IsOpenable) {
            self.get_obj_prop(exit_target, Property::Destination)
        } else {
            Some(exit_target)
        };
        self.move_object(PLAYER_ID, dest_id);
        self.emit_output(&format!(
            "{} {}.\n",
            capitalise_first(ActionType::Go.conjugate(&self.persona, &self.registry)),
            dir.to_str(),
        ));
        self.action_look_around();
    }
    pub fn action_take(&mut self, ids: Vec<ObjectId>, is_plural: bool, silent: bool) {
        let mut successful_ids = Vec::new();
        for id in ids {
            if id == PLAYER_ID {
                continue;
            }
            if self.is_truthy(id, Property::IsNPC) {
                if !silent {
                    self.emit_output("Δεν μπορείς να βάλεις έναν χαρακτήρα στις αποσκευές σου\n");
                }
                continue;
            }
            // if !self.is_truthy(id, Property::IsTakeable) {
            //     if !silent {
            //         self.emit_output("Δεν μπορείς να το σηκώσεις.\n");
            //     }
            //     continue;
            // }
            let is_held = self.is_held_by_player(id);
            if is_held {
                self.move_object(id, Some(PLAYER_ID));
                if !is_plural && !silent {
                    self.emit_output(&format!(
                        "Το {} ήδη\n",
                        if let Persona::Singular = self.persona {
                            "έχεις"
                        } else {
                            "έχετε"
                        }
                    ));
                };
                continue;
            }
            self.move_object(id, Some(PLAYER_ID));
            successful_ids.push(id);
        }
        if successful_ids.is_empty() {
            return;
        }
        if is_plural && successful_ids.len() > 1 {
            if !silent {
                self.emit_output(&format!(
                    "{} ",
                    capitalise_first(ActionType::Take.conjugate(&self.persona, &self.registry))
                ));
                let _ = self.print_resolved_noun(
                    successful_ids[0],
                    Case::PluralAccusative,
                    None,
                    false,
                );
                self.emit_output(".\n");
            }
        } else {
            // Mixed gender case (print items individually)
            if !silent {
                self.print_list(&successful_ids, ActionType::Take);
            }
        }
    }

    pub fn action_drop(&mut self, ids: Vec<ObjectId>, is_plural: bool) {
        let Some(room_id) = self.get_obj_prop(PLAYER_ID, Property::Location) else {
            self.emit_output("Βρίσκεσαι στο πουθενά.\n");
            return;
        };
        let mut dropped_ids = Vec::new();
        for id in ids {
            let is_held = self.is_held_by_player(id);
            if is_held {
                self.move_object(id, Some(room_id));
                dropped_ids.push(id);
            } else if !is_plural {
                self.emit_output(&format!(
                    "Δεν το {} αυτό πάνω {}.\n",
                    if let Persona::Singular = self.persona {
                        "έχεις"
                    } else {
                        "έχετε"
                    },
                    if let Persona::Singular = self.persona {
                        "σου"
                    } else {
                        "σας"
                    }
                ));
            }
        }
        if dropped_ids.is_empty() {
            return;
        }
        if is_plural && dropped_ids.len() > 1 {
            self.emit_output(&format!(
                "{} ",
                ActionType::Drop.conjugate(&self.persona, &self.registry)
            ));
            self.print_resolved_noun(dropped_ids[0], Case::PluralAccusative, None, false);
            self.emit_output(".\n");
        } else {
            self.print_list(&dropped_ids, ActionType::Drop);
        }
    }

    pub fn action_put_in(&mut self, ids: Vec<ObjectId>, container_id: ObjectId, is_plural: bool) {
        if !self.is_container_open(container_id) {
            self.emit_output(&format!(
                "Δεν {} να {} τίποτα εκεί.\n",
                if let Persona::Singular = self.persona {
                    "μπορείς"
                } else {
                    "μπορείτε"
                },
                ActionType::Put.conjugate(&self.persona, &self.registry)
            ));
            return;
        }
        for id in ids {
            if !self.has_capacity(container_id) {
                self.emit_output("Δεν χωράει άλλο αντικείμενο.\n");
                break;
            }
            if self.verify_and_take(id) {
                self.move_object(id, Some(container_id));
                self.emit_output(&format!(
                    "{} ",
                    capitalise_first(ActionType::Put.conjugate(&self.persona, &self.registry))
                ));
                let case = if is_plural {
                    Case::PluralAccusative
                } else {
                    Case::Accusative
                };
                let _ = self.print_resolved_noun(id, case, self.get_adj_id(id), false);
                self.emit_output(&format!(" μέσα "));
                if let Ok(prep) = self.render_preposition(container_id, Case::Accusative) {
                    self.emit_output(&prep);
                }
                if let Ok(name) = self.render_name(container_id, Case::Accusative) {
                    self.emit_output(&name);
                }
                self.emit_output(&format!(".\n"));
            }
        }
    }

    pub fn action_look_around(&mut self) {
        let conj_verb = if let Persona::Singular = self.persona {
            "Βρίσκεσαι"
        } else {
            "Βρίσκεστε"
        };
        let Some(room_id) = self.get_obj_prop(PLAYER_ID, Property::Location) else {
            self.emit_output(&format!("{} στο κενό.\n", conj_verb));
            return;
        };
        self.emit_output(&format!("{} ", conj_verb));
        if let Ok(prep) = self.render_preposition(room_id, Case::Accusative) {
            self.emit_output(&prep);
        }
        if let Ok(name) = self.render_name(room_id, Case::Accusative) {
            self.emit_output(&name);
        }
        self.emit_output(".\n");
        // Print the Room Description (From Property or String Table)

        if let Some(str_id) = self.get_str_prop(room_id, Property::Description) {
            let text = self
                .world
                .image
                .string_table
                .get(str_id.0 as usize)
                .unwrap();
            self.emit_output(&format!("{}\n", capitalise_first(text)));
        }
        self.list_room_contents(room_id);
    }

    pub fn action_look(&mut self, obj_id: ObjectId) {
        if let Some(str_id) = self.get_str_prop(obj_id, Property::Description) {
            let text = self
                .world
                .image
                .string_table
                .get(str_id.0 as usize)
                .unwrap();
            self.emit_output(&format!("{}\n", capitalise_first(text)));
        } else {
            if let Some(&id) = self
                .world
                .image
                .objects
                .get(&obj_id)
                .and_then(|o| o.names.get(&Case::Nominative))
            {
                self.emit_output(&format!(
                    "{}: Είναι ένα συνηθισμένο αντικείμενο.\n",
                    capitalise_first(self.get_text(id))
                ));
            }
        }
    }
    pub fn action_open(&mut self, ids: Vec<ObjectId>, is_plural: bool) {
        let mut successful_ids = Vec::new();
        for id in ids {
            if !self.is_truthy(id, Property::IsOpenable) {
                self.emit_output(&format!(
                    "Δεν {} να {} ",
                    if let Persona::Singular = self.persona {
                        "μπορείς"
                    } else {
                        "μπορείτε"
                    },
                    ActionType::Open.to_infinitive(&self.registry)
                ));
                let _ = self.print_resolved_noun(id, Case::Accusative, self.get_adj_id(id), false);
                self.emit_output(".\n");
                continue;
            }

            if self.is_truthy(id, Property::IsOpen) {
                if !is_plural {
                    self.print_resolved_noun(id, Case::Nominative, self.get_adj_id(id), false);
                    self.emit_output(" είναι ήδη ανοιχτό.\n");
                }
                continue;
            }

            if self.is_truthy(id, Property::IsLocked) {
                if !self.attempt_implicit_unlock(id) {
                    continue;
                }
            }

            if let Some(obj) = self.world.image.objects.get_mut(&id) {
                obj.properties.insert(Property::IsOpen, Value::Int(1));
                successful_ids.push(id);
            }
        }
        if !successful_ids.is_empty() {
            self.print_list(&successful_ids, ActionType::Open);
        }
    }

    pub fn attempt_implicit_unlock(&mut self, target_id: ObjectId) -> bool {
        if self.action_unlock(target_id, None, true) {
            self.emit_output(&format!(
                "(Πρώτα {} ",
                ActionType::Unlock.conjugate(&self.persona, &self.registry)
            ));
            self.print_resolved_noun(
                target_id,
                Case::Accusative,
                self.get_adj_id(target_id),
                false,
            );
            self.emit_output(" με το κλειδί)\n");
            return true;
        }
        self.emit_output("Προσπαθείς να το ανοίξεις, αλλά ");
        self.print_resolved_noun(
            target_id,
            Case::Nominative,
            self.get_adj_id(target_id),
            false,
        );
        self.emit_output(" είναι κλειδωμένο.\n");
        false
    }

    pub fn action_unlock(
        &mut self,
        target_id: ObjectId,
        key_id: Option<ObjectId>,
        silent: bool,
    ) -> bool {
        // Check if it's locked
        if !self.is_truthy(target_id, Property::IsLocked) {
            if !silent {
                self.emit_output("Δεν είναι κλειδωμένο.\n");
                return false;
            }
        }
        // Determine which key is required
        let Some(required_key) = self.get_obj_prop(target_id, Property::KeyID) else {
            if !silent {
                self.emit_output("Δεν φαίνεται να υπάρχει κλειδαριά.\n");
            }
            return false;
        };

        let key_to_use = key_id.unwrap_or(required_key);
        if key_to_use != required_key {
            if !silent {
                self.emit_output("Αυτό το κλειδί δεν ταιριάζει.\n");
            }
            return false;
        }
        if !self.verify_and_take(key_to_use) {
            return false;
        }
        // Check if the player has the key on him
        // If success, unlock it
        if let Some(obj) = self.world.image.objects.get_mut(&target_id) {
            obj.properties.insert(Property::IsLocked, Value::Int(0));
            if !silent {
                self.emit_output("Ξεκλείδωσες ");
                self.print_resolved_noun(
                    target_id,
                    Case::Accusative,
                    self.get_adj_id(target_id),
                    false,
                );
                self.emit_output(".\n");
            }
            return true;
        }
        false
    }

    pub fn action_inventory(&mut self) {
        let held_items: Vec<ObjectId> = self
            .world
            .image
            .objects
            .keys()
            .copied()
            .filter(|&obj_id| self.get_obj_prop(obj_id, Property::Location) == Some(PLAYER_ID))
            .collect();
        if held_items.is_empty() {
            self.emit_output("Δεν κρατάς τίποτα\n");
        } else {
            self.emit_output("Κρατάς:\n");
            for id in held_items {
                self.emit_output("- ");
                self.print_resolved_noun(id, Case::Accusative, self.get_adj_id(id), false);
                self.emit_output("\n");
                if self.has_capacity(id) && self.is_container_open(id) {
                    self.list_sub_contents(id, 1);
                }
            }
        }
    }
    pub fn action_talk(&mut self, npc_id: ObjectId) {
        if self.is_truthy(npc_id, Property::IsNPC) {
            if let Ok(t) = self.try_execute_script(npc_id, &ActionType::Talk, vec![]) {
                if t {
                    return;
                } else {
                    self.emit_output("Δεν φαίνεται να θέλει να σου μιλήσει.\n");
                }
            }
        } else {
            self.emit_output("Δεν μπορείς να μιλήσεις σε αυτό.\n");
        }
    }

    pub fn tick_npcs(&mut self) -> Result<(), RuntimeError> {
        let npc_ids: Vec<ObjectId> = self
            .world
            .image
            .objects
            .keys()
            .copied()
            .filter(|&id| self.is_truthy(id, Property::IsNPC))
            .collect();
        for npc_id in npc_ids {
            // If the NPC has an autonomous routine mapped to SystemTick, run it!
            // This lets scripts make hostile guards attack players in the same room.
            self.try_execute_script(npc_id, &ActionType::SystemTick, vec![])?;
        }
        Ok(())
    }
}
