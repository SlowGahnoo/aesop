use std::collections::HashMap;

use aesop::vm::types::*;
use aesop::vm::vm::PLAYER_ID;
use aesop::vm::world::WorldState;

pub const ROOM_A_ID: ObjectId  = ObjectId(10);
pub const ROOM_B_ID: ObjectId  = ObjectId(11);
pub const SWORD_ID: ObjectId   = ObjectId(20);
pub const KEY_A_ID: ObjectId   = ObjectId(30);
pub const KEY_B_ID: ObjectId   = ObjectId(31);

pub struct TestEnv {
    pub image: GameImage,
}

impl TestEnv {
    pub fn new() -> Self {
        let mut objects = HashMap::new();

        let string_table = vec![
            "".to_string(),        
            "κλειδί".to_string(),  
            "κλειδί".to_string(),  
        ];

        let str_key_nom = StringId(1);
        let str_key_acc = StringId(2);

        // 2. USE THE GENUINE PLAYER_ID HERE TO SETUP THE MOCK OBJECT
        let mut player = GameObject::new(PLAYER_ID, Gender::Masculine);
        player.properties.insert(Property::Location, Value::Object(ROOM_A_ID));
        objects.insert(PLAYER_ID, player);

        // Setup Room A
        let room_a = GameObject::new(ROOM_A_ID, Gender::Neuter);
        objects.insert(ROOM_A_ID, room_a);

        // Setup Duplicate Keys for Ambiguity testing
        let mut key_a = GameObject::new(KEY_A_ID, Gender::Neuter);
        key_a.names.insert(Case::Nominative, str_key_nom);
        key_a.names.insert(Case::Accusative, str_key_acc);
        key_a.properties.insert(Property::Location, Value::Object(ROOM_A_ID));
        objects.insert(KEY_A_ID, key_a);

        let mut key_b = GameObject::new(KEY_B_ID, Gender::Neuter);
        key_b.names.insert(Case::Nominative, str_key_nom);
        key_b.names.insert(Case::Accusative, str_key_acc);
        key_b.properties.insert(Property::Location, Value::Object(ROOM_A_ID));
        objects.insert(KEY_B_ID, key_b);

        let image = GameImage {
            objects,
            string_table,
            verbs: HashMap::new(),
            adj_dict: Default::default(),
            adjectives: Default::default(),
            noun_dict: Default::default(),
            bytecode: vec![],
        };

        Self { image }
    }

    pub fn world(&mut self) -> WorldState<'_> {
        WorldState::new(&mut self.image)
    }
}
