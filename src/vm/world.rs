use std::collections::HashMap;

use serde::Deserialize;
use serde::Serialize;

use crate::vm::types::*;
use crate::vm::vm::*;

#[derive(Debug)]
pub struct WorldState<'a> {
    pub image: &'a mut GameImage,
    pub turns: u32,
    pub score: u32,
}

impl<'a> WorldState<'a> {
    pub fn new(image: &'a mut GameImage) -> Self {
        Self {
            image,
            turns: 0,
            score: 0,
        }
    }

    pub fn move_object(&mut self, obj_id: ObjectId, new_parent: Option<ObjectId>) {
        if let Some(obj) = self.image.objects.get_mut(&obj_id) {
            match new_parent {
                Some(parent) => {
                    obj.properties
                        .insert(Property::Location, Value::Object(parent));
                }
                None => {
                    obj.properties.insert(Property::Location, Value::Null);
                }
            }
        }
    }

    pub fn is_truthy(&self, id: ObjectId, prop: Property) -> bool {
        self.image
            .objects
            .get(&id)
            .map_or(false, |obj| obj.get_property(prop).is_truthy())
    }

    pub fn get_obj_prop(&self, id: ObjectId, prop: Property) -> Option<ObjectId> {
        self.image
            .objects
            .get(&id)
            .and_then(|obj| obj.get_property(prop).as_obj())
    }

    pub fn get_int_prop(&self, id: ObjectId, prop: Property) -> Option<i32> {
        self.image
            .objects
            .get(&id)
            .and_then(|obj| obj.get_property(prop).as_int())
    }

    pub fn get_str_prop(&self, id: ObjectId, prop: Property) -> Option<StringId> {
        self.image
            .objects
            .get(&id)
            .and_then(|obj| obj.get_property(prop).as_str())
    }

    pub fn get_text(&self, id: StringId) -> &str {
        self.image
            .string_table
            .get(id.0 as usize)
            .map(|s| s.as_str())
            .unwrap_or("[ΣΦΑΛΜΑ]")
    }

    pub fn add_dynamic_string(&mut self, s: String) -> u32 {
        let idx = self.image.string_table.len() as u32;
        self.image.string_table.push(s);
        idx
    }

    pub fn get_property_value(
        &self,
        obj_id: ObjectId,
        prop: Property,
    ) -> Result<Value, RuntimeError> {
        if obj_id == SYSTEM_ID {
            return match prop {
                Property::Score => Ok(Value::Int(self.score as i32)),
                Property::Turns => Ok(Value::Int(self.turns as i32)),
                _ => Ok(Value::Null),
            };
        }
        if prop == Property::Inventory && obj_id == PLAYER_ID {
            if !self.image.objects.contains_key(&obj_id) {
                return Err(RuntimeError::NonExistentObject(obj_id));
            }
            let mut inv_elements = Vec::new();
            for (item_id, _item_obj) in &self.image.objects {
                if self.get_obj_prop(*item_id, Property::Location) == Some(obj_id) {
                    inv_elements.push(Value::Object(*item_id));
                }
            }
            return Ok(Value::List(inv_elements));
        }
        let obj = self
            .image
            .objects
            .get(&obj_id)
            .ok_or(RuntimeError::NonExistentObject(obj_id))?;
        Ok(obj.properties.get(&prop).cloned().unwrap_or(Value::Null))
    }
    pub fn set_property_value(
        &mut self,
        obj_id: ObjectId,
        prop: Property,
        value: Value,
    ) -> Result<(), RuntimeError> {
        if obj_id == SYSTEM_ID {
            match prop {
                Property::Score => self.score = value.as_int().unwrap() as u32,
                Property::Turns => self.turns = value.as_int().unwrap() as u32,
                _ => return Err(RuntimeError::InvalidPropertyId(prop as i32)),
            }
            return Ok(());
        }
        if !self.image.objects.contains_key(&obj_id) {
            return Err(RuntimeError::NonExistentObject(obj_id));
        }
        match prop {
            Property::Inventory => {
                // modifications must happen by updating an object's
                // individual property instead
                return Err(RuntimeError::InvalidPropertyId(prop as i32));
            }
            Property::Location => {
                if let Value::Object(dest_room_id) = value {
                    self.move_object(obj_id, Some(dest_room_id));
                } else if let Value::Null = value {
                    self.move_object(obj_id, None);
                } else {
                    return Err(RuntimeError::TypeMismatch {
                        expected: "Object or Null".into(),
                        found: value,
                    });
                }
            }
            _ => {
                if let Some(obj) = self.image.objects.get_mut(&obj_id) {
                    obj.properties.insert(prop, value);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SaveData {
    pub turns: u32,
    pub score: u32,
    pub object_locations: HashMap<ObjectId, Value>,
    pub globals: Vec<Value>,
}

impl<'b, 'a> VM<'b, 'a> {
    pub fn save_game(&self, filename: &str) -> Result<(), Box<dyn std::error::Error>> {
        let mut object_locations: HashMap<ObjectId, Value> = HashMap::new();
        for (id, _) in &self.world.image.objects {
            object_locations.insert(
                *id,
                self.get_property_value(*id, Property::Location)
                    .unwrap_or(Value::Null),
            );
        }
        let snapshot = SaveData {
            turns: self.world.turns,
            score: self.world.score,
            object_locations,
            globals: self.globals.clone(),
        };
        let json_string = serde_json::to_string_pretty(&snapshot)?;
        std::fs::write(filename, json_string)?;
        Ok(())
    }
    pub fn load_game(&mut self, filename: &str) -> Result<(), Box<dyn std::error::Error>> {
        let json_string = std::fs::read_to_string(filename)?;
        let snapshot: SaveData = serde_json::from_str(&json_string)?;

        self.world.turns = snapshot.turns;
        self.world.score = snapshot.score;
        for (id, location) in snapshot.object_locations {
            let _ = self.set_property_value(id, Property::Location, location);
        }
        self.globals = snapshot.globals;

        self.stack.clear();
        self.call_stack.clear();
        self.frame_stack.clear();
        self.pc = 0;
        self.bp = 0;
        self.running = false;
        Ok(())
    }
}
