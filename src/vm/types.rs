use crate::vm::actions::*;
use crate::vm::opcodes::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use strum::FromRepr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AdjectiveId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StringId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VerbId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Value {
    Int(i32),
    Object(ObjectId),
    String(StringId),
    List(Vec<Value>),
    Null,
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Int(0) | Value::Null => false,
            _ => true, // Objects, Strings and non-zero Ints are true
        }
    }
    pub fn is_falsy(&self) -> bool {
        !self.is_truthy()
    }
    /// Returns the integer value or 0 if it's not an Int
    pub fn as_int(&self) -> Option<i32> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<StringId> {
        match self {
            Value::String(id) => Some(*id),
            _ => None,
        }
    }

    /// Returns the object ID or 0 if it's not an Object
    pub fn as_obj(&self) -> Option<ObjectId> {
        match self {
            Value::Object(id) => Some(*id),
            Value::Int(id) => Some(ObjectId(*id as u32)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromRepr, Serialize, Deserialize)]
#[repr(i32)]
pub enum Property {
    // ==========================================
    // 1. SYSTEM METADATA & GLOBALS
    // ==========================================
    /// Special system-wide variable tracker (e.g., used when Object ID == 1)
    GlobalValue,
    Score,
    Turns,

    // ==========================================
    // 2. CORE IDENTITY & TEXT RESOLUTION
    // ==========================================
    /// Pointer to the primary string table index for the object's description
    Description,
    /// Pointer to an adjective string table index (used for disambiguation, e.g., "gold" key vs "silver" key)
    Adjective,
    /// Bitmask or specific indicator for alternative name matching (replaces raw NameMap if handled cleanly)
    NameMap,

    // ==========================================
    // 3. PHYSICAL LAWS & CONTAINMENT
    // ==========================================
    /// The physical parent object or room containing this entity (0 = Limbo/Player Inventory, etc.)
    Location,
    /// The physical weight of an object (or Player Score if tracked globally)
    Weight,
    /// Maximum weight or volume a container can hold
    Capacity,
    /// Flag tracking whether an item is carried, dropped, or hidden in darkness
    IsVisible,
    /// Flag tracking if an item can be picked up by the player
    IsTakeable,

    // ==========================================
    // 4. INTERACTION MECHANICS (Doors, Containers)
    // ==========================================
    /// Structural state of an entry point or chest
    IsOpen,
    /// Can this item change from closed to open?
    IsOpenable,
    /// Structural state of a lock
    IsLocked,
    /// Stores the exact Object ID of the item required to unlock this entity
    KeyID,
    IsNPC,
    IsHostile,

    // ==========================================
    // 5. SPATIAL TOPOLOGY (Compass Connections)
    // ==========================================
    /// If an item is an asset like a door, portal, or mirror, where does it lead?
    Destination,

    // Core directional exits mapped cleanly to plain integers
    ExitNorth,
    ExitSouth,
    ExitEast,
    ExitWest,
    ExitUp,
    ExitDown,
    Inventory,
}

use std::str::FromStr;
impl FromStr for Property {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            // System Variables
            "global_value" | "καθολικη_τιμη" => Ok(Property::GlobalValue),

            // Identity & Text Lookups
            "location" | "θεση" | "τοποθεσια" => Ok(Property::Location),
            "description_id" | "περιγραφη" => Ok(Property::Description),
            "adjective" | "επιθετο" => Ok(Property::Adjective),
            "name" | "ονομα" | "namemap" => Ok(Property::NameMap),

            // Physical Rules
            "weight" | "βαρος" => Ok(Property::Weight),
            "capacity" | "χωρητικοτητα" => Ok(Property::Capacity),
            "is_visible" | "ορατο" => Ok(Property::IsVisible),
            "is_takeable" | "παρσιμο" => Ok(Property::IsTakeable),

            // Interaction States
            "is_open" | "ανοιχτο" => Ok(Property::IsOpen),
            "is_openable" | "ανοίγει" => Ok(Property::IsOpenable),
            "is_locked" | "κλειδωμενο" => Ok(Property::IsLocked),
            "key_id" | "κλειδι" => Ok(Property::KeyID),
            "destination" | "προορισμος" => Ok(Property::Destination),
            "is_npc" | "ειναι_npc" => Ok(Property::IsNPC),
            "is_hostile" | "ειναι_εχθρικο" => Ok(Property::IsHostile),

            // Cardinal Exits
            "north" | "βορεια" => Ok(Property::ExitNorth),
            "south" | "νοτια" => Ok(Property::ExitSouth),
            "east" | "ανατολικα" => Ok(Property::ExitEast),
            "west" | "δυτικα" => Ok(Property::ExitWest),
            "up" | "πανω" => Ok(Property::ExitUp),
            "down" | "κατω" => Ok(Property::ExitDown),
            "inventory" => Ok(Property::Inventory),

            _ => Err(()),
        }
    }
}

impl Property {
    /// Returns a list of all recognized string keys for properties
    pub fn all_strings() -> &'static [&'static str] {
        &[
            // System Variables
            "global_value",
            "καθολικη_τιμη",
            // Identity & Text Lookups
            "location",
            "θεση",
            "τοποθεσια",
            "description_id",
            "περιγραφη",
            "adjective",
            "επιθετο",
            "name",
            "ονομα",
            "namemap",
            // Physical Rules
            "weight",
            "βαρος",
            "capacity",
            "χωρητικοτητα",
            "is_visible",
            "ορατο",
            "is_takeable",
            "παρσιμο",
            // Interaction States
            "is_open",
            "ανοιχτο",
            "is_openable",
            "ανοίγει",
            "is_locked",
            "κλειδωμενο",
            "key_id",
            "κλειδι",
            "destination",
            "προορισμος",
            "is_npc",
            "ειναι_npc",
            "is_hostile",
            "ειναι_εχθρικο",
            // Cardinal Exits
            "north",
            "βορεια",
            "south",
            "νοτια",
            "east",
            "ανατολικα",
            "west",
            "δυτικα",
            "up",
            "πανω",
            "down",
            "κατω",
            "inventory",
        ]
    }
}

#[derive(Debug, Clone, Copy, FromRepr, PartialEq, Eq)]
#[repr(i32)]
pub enum Direction {
    North,
    South,
    East,
    West,
    Up,
    Down,
}

impl Direction {
    pub fn from_string(s: &str) -> Option<Self> {
        match s {
            "βορεια" | "β" | "n" => Some(Direction::North),
            "νοτια" | "ν" | "s" => Some(Direction::South),
            "ανατολικα" | "α" | "e" => Some(Direction::East),
            "δυτικα" | "δ" | "w" => Some(Direction::West),
            "πανω" => Some(Direction::Up),
            "κατω" => Some(Direction::Down),
            _ => None,
        }
    }
    pub fn to_str(&self) -> &str {
        match self {
            Direction::North => "βόρεια",
            Direction::South => "νότια",
            Direction::East => "ανατολικά",
            Direction::West => "δυτικά",
            Direction::Up => "πάνω",
            Direction::Down => "κάτω",
        }
    }
    pub fn to_property_id(&self) -> Option<Property> {
        match self {
            Direction::North => Some(Property::ExitNorth),
            Direction::South => Some(Property::ExitSouth),
            Direction::East => Some(Property::ExitEast),
            Direction::West => Some(Property::ExitWest),
            Direction::Up => Some(Property::ExitUp),
            Direction::Down => Some(Property::ExitDown),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum Gender {
    Masculine,
    Feminine,
    Neuter,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Adjective {
    pub stem: String,
    pub pattern: AdjectivePattern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRepr, Serialize, Deserialize)]
#[repr(i32)]
pub enum AdjectivePattern {
    OsIO,    // -ος, -η, -ο   (χρυσός, χρυσή, χρυσό)
    OsAO,    // -ος, -α, -ο   (σιδερένιος, σιδερένια, σιδερένιο)
    YsIaY,   // -υς, -ια, -υ  (βαρύς, βαριά, βαρύ)
    IsIsEs,  // -ης, -ης, -ες (ασφαλής, ασφαλής, ασφαλές) -> ΝΕΟ
    IosIaIo, // -ιος, -ια, -ιο (ασημένιος, ασημένια, ασημένιο) -> ΝΕΟ
}

impl Adjective {
    pub fn decline(&self, gender: &Gender, case: &Case) -> String {
        let suffix = match self.pattern {
            AdjectivePattern::YsIaY => match (gender, case) {
                (Gender::Masculine, Case::Nominative) => "ύς",
                (Gender::Masculine, Case::Accusative) => "ύ",
                (Gender::Masculine, Case::Genitive) => "ιού",
                (Gender::Masculine, Case::Vocative) => "ύ",

                (Gender::Feminine, Case::Nominative | Case::Accusative) => "ιά",
                (Gender::Feminine, Case::Genitive) => "ιάς",

                (Gender::Neuter, Case::Nominative | Case::Accusative | Case::Vocative) => "ύ",
                (Gender::Neuter, Case::Genitive) => "ιού",

                (Gender::Masculine, Case::PluralNominative) => "ιοί",
                (Gender::Masculine, Case::PluralAccusative) => "ιούς",
                (Gender::Feminine, Case::PluralNominative | Case::PluralAccusative) => "ιές",
                (Gender::Neuter, Case::PluralNominative | Case::PluralAccusative) => "ιά",
                (_, Case::PluralGenitive) => "ιών",
                _ => "ύ",
            },

            AdjectivePattern::IsIsEs => match (gender, case) {
                (Gender::Masculine | Gender::Feminine, Case::Nominative) => "ής",
                (Gender::Masculine | Gender::Feminine, Case::Accusative) => "ή",
                (Gender::Masculine | Gender::Feminine, Case::Genitive) => "ούς",
                (Gender::Masculine | Gender::Feminine, Case::Vocative) => "ής",

                (Gender::Neuter, Case::Nominative | Case::Accusative | Case::Vocative) => "ές",
                (Gender::Neuter, Case::Genitive) => "ούς",

                (
                    Gender::Masculine | Gender::Feminine,
                    Case::PluralNominative | Case::PluralAccusative,
                ) => "είς",

                (Gender::Neuter, Case::PluralNominative | Case::PluralAccusative) => "ή",

                (_, Case::PluralGenitive) => "ών",
                _ => "ής",
            },

            AdjectivePattern::IosIaIo => match (gender, case) {
                (Gender::Masculine, Case::Nominative) => "ιος",
                (Gender::Masculine, Case::Accusative) => "ιο",
                (Gender::Masculine, Case::Genitive) => "ιου",
                (Gender::Masculine, Case::Vocative) => "ιε",

                (Gender::Feminine, Case::Nominative | Case::Accusative) => "ια",
                (Gender::Feminine, Case::Genitive) => "ιας",

                (Gender::Neuter, Case::Nominative | Case::Accusative | Case::Vocative) => "ιο",
                (Gender::Neuter, Case::Genitive) => "ιου",

                (Gender::Masculine, Case::PluralNominative) => "ιοι",
                (Gender::Masculine, Case::PluralAccusative) => "ιους",
                (Gender::Feminine, Case::PluralNominative | Case::PluralAccusative) => "ιες",
                (Gender::Neuter, Case::PluralNominative | Case::PluralAccusative) => "ια",
                (_, Case::PluralGenitive) => "ιων",
                _ => "ιος",
            },

            _ => match (gender, case) {
                (Gender::Masculine, Case::Nominative) => "ος",
                (Gender::Masculine, Case::Accusative) => "ο",
                (Gender::Masculine, Case::Genitive) => "ου",
                (Gender::Masculine, Case::Vocative) => "ε",

                (Gender::Feminine, Case::Nominative | Case::Accusative) => {
                    if let AdjectivePattern::OsAO = self.pattern {
                        "α"
                    } else {
                        "η"
                    }
                }
                (Gender::Feminine, Case::Genitive) => {
                    if let AdjectivePattern::OsAO = self.pattern {
                        "ας"
                    } else {
                        "ης"
                    }
                }

                (Gender::Neuter, Case::Nominative | Case::Accusative | Case::Vocative) => "ο",
                (Gender::Neuter, Case::Genitive) => "ου",

                (Gender::Masculine, Case::PluralNominative) => "οι",
                (Gender::Masculine, Case::PluralAccusative) => "ους",
                (Gender::Feminine, Case::PluralNominative | Case::PluralAccusative) => "ες",
                (Gender::Neuter, Case::PluralNominative | Case::PluralAccusative) => "α",
                (_, Case::PluralGenitive) => "ων",
                _ => "ος",
            },
        };

        format!("{}{}", self.stem, suffix)
    }
}

#[derive(Debug, PartialEq, Eq, Hash, Clone, Copy, FromRepr, Serialize, Deserialize)]
#[repr(i32)]
pub enum Case {
    Nominative,
    Genitive,
    Accusative,
    Vocative,
    PluralNominative,
    PluralGenitive,
    PluralAccusative,
    PluralVocative,
}
#[derive(Debug)]
pub enum Persona {
    Singular,
    Plural,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledVerb {
    pub grammar: CustomVerbStrings,
    pub forms: Vec<String>,
}

#[derive(Debug)]
pub struct Command {
    pub verb: ActionType,
    pub targets: Vec<Target>, // Direct Object(s) (DO)
    pub prep_target: Target,  // Indirect Object (IO)
    pub prep_role: PrepRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepRole {
    In,    // Locative
    With,  // Instrumental
    To,    // Dative
    About, //
    None,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    Single(ObjectId),
    Ambiguous(Vec<ObjectId>),
    All(Vec<ObjectId>),
    Direction(Direction),
    None,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameObject {
    pub id: ObjectId,
    pub names: HashMap<Case, StringId>,
    pub names_plural: HashMap<Case, StringId>,
    pub gender: Gender,
    pub properties: HashMap<Property, Value>,
    pub scripts: HashMap<VerbId, usize>, // maps VerbId to instruction pointer index
}

impl GameObject {
    pub fn new(id: ObjectId, gender: Gender) -> Self {
        Self {
            id,
            gender,
            names: HashMap::new(),
            names_plural: HashMap::new(),
            properties: HashMap::new(),
            scripts: HashMap::new(),
        }
    }
    pub fn get_property(&self, prop: Property) -> Value {
        self.properties.get(&prop).cloned().unwrap_or(Value::Null)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameImage {
    pub bytecode: Vec<OpCode>,
    pub string_table: Vec<String>,
    pub objects: HashMap<ObjectId, GameObject>,
    // Adjective Blueprints
    pub adjectives: HashMap<AdjectiveId, Adjective>,
    pub verbs: HashMap<VerbId, CompiledVerb>,
    // Runtime Lookup Maps
    pub adj_dict: HashMap<String, AdjectiveId>,
    pub noun_dict: HashMap<String, ObjectId>,
}
