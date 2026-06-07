use crate::vm::actions::*;
use crate::vm::grammar::*;
use crate::vm::types::*;
use crate::vm::world::WorldState;
use std::collections::{HashMap, HashSet};
use tracing::{debug, error, instrument, warn};

#[derive(Debug, Clone)]
pub enum Token {
    Verb(ActionType),
    Noun(String),
    Adjective(AdjectiveId),
    Preposition(PrepRole),
    Article(Gender, Case),
    Conjunction,
    Direction(Direction),
    All,
}

#[derive(Debug)]
struct TokenStream {
    tokens: Vec<Token>,
    position: usize,
}

impl TokenStream {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }
    fn next(&mut self) -> Option<Token> {
        if self.position < self.tokens.len() {
            let tok = self.tokens[self.position].clone();
            self.position += 1;
            Some(tok)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub enum ASTNode {
    Command {
        verb: ActionType,
        direct_objects: Vec<ASTNode>, 
        prep_phrase: Option<Box<ASTNode>>, // Option holding a PrepositionPhrase node
    },
    NounPhrase {
        adjective: Option<AdjectiveId>,
        noun_text: String,
    },
    PrepositionPhrase {
        role: PrepRole,
        object: Box<ASTNode>,
    },
    Direction(Direction),
    All,
}

#[derive(Debug)]
pub struct CommandParser {
    pub noun_dict: HashMap<String, Vec<ObjectId>>,
    pub adj_dict: HashMap<String, Vec<AdjectiveId>>,
    pub verb_dict: HashMap<String, VerbId>,
    pub fillers: HashSet<String>,
}

impl CommandParser {
    pub fn new() -> Self {
        let mut parser = Self {
            noun_dict: HashMap::new(),
            adj_dict: HashMap::new(),
            verb_dict: HashMap::new(),
            fillers: HashSet::new(),
        };
        parser.register_fillers();
        parser
    }

    pub fn build_dictionary(&mut self, world: &WorldState) {
        self.noun_dict.clear();
        self.adj_dict.clear();
        self.verb_dict.clear();
        self.register_verbs();
        for (id, compiled_verb) in world.image.verbs.iter() {
            self.register_custom_verb(*id, &compiled_verb.forms);
        }

        for (id, obj) in world.image.objects.iter() {
            for &string_id in obj.names.values() {
                let key = strip_accents(&world.get_text(string_id).to_lowercase());
                self.noun_dict.entry(key).or_insert_with(Vec::new).push(*id);
            }
            for &string_id in obj.names_plural.values() {
                let key = strip_accents(&world.get_text(string_id).to_lowercase());
                self.noun_dict.entry(key).or_insert_with(Vec::new).push(*id);
            }
        }
        for (id, adj) in world.image.adjectives.iter() {
            let key = strip_accents(&adj.stem.to_lowercase());
            self.adj_dict.entry(key).or_insert_with(Vec::new).push(*id);
        }
    }

    pub fn register_verbs(&mut self) {
        let verb_mappings = vec![
            (0, vec!["δες", "κοιτα", "εξετασε", "κοιταξε"]), // Look
            (1, vec!["παρε", "αρπαξε", "σηκωσε", "μαζεψε"]), // Take
            (2, vec!["ανοιξε", "ανοιξτο"]),                  // Open
            (3, vec!["αφησε", "παρατα", "ριξε"]),            // Drop
            (4, vec!["inventory", "πραγματα", "αντικειμενα", "i", "π"]), // Inventory
            (5, vec!["βαλε", "τοποθετησε"]),                 // Put (Indirect)
            (6, vec!["ξεκλειδωσε"]),
            (7, vec!["πηγαινε", "προχωρα"]),
            (8, vec!["μίλα", "μίλησε"]),
        ];

        for (id, synonyms) in verb_mappings {
            for word in synonyms {
                let verb = strip_accents(&word.to_lowercase());
                self.verb_dict.insert(verb, VerbId(id));
            }
        }
    }
    pub fn register_custom_verb(&mut self, id: VerbId, forms: &[String]) {
        for form in forms {
            let normalized_verb = strip_accents(&form.to_lowercase());
            self.verb_dict.insert(normalized_verb, id);
        }
    }

    pub fn register_fillers(&mut self) {
        let fillers = vec![
            "ο",
            "η",
            "το",
            "οι",
            "τα", // Nominative articles
            "του",
            "της",
            "των", // Genitive articles
            "τον",
            "την",
            "τους",
            "τις", // Accusative articles
            "στο",
            "στη",
            "στην",
            "στους",
            "στις", // Prepositions
            "με",
            "απο",
            "για", // Simple prepositions
        ];

        for word in fillers {
            let filler = strip_accents(&word.to_lowercase());
            self.fillers.insert(filler);
        }
    }
    #[instrument(skip(self), level = "debug")]
    fn tokenize(&self, input: &str) -> Vec<Token> {
        let raw_words: Vec<String> = input
            .to_lowercase()
            .split_whitespace()
            .map(|s| strip_accents(s))
            .collect();
        let mut tokens = Vec::new();
        for word in raw_words {
            if let Some(dir) = Direction::from_string(&word) {
                tokens.push(Token::Direction(dir));
            } else if matches!(word.as_str(), "ολα" | "ολες" | "ολους") {
                tokens.push(Token::All);
            } else if matches!(
                word.as_str(),
                "στο" | "στη" | "στην" | "μεσα" | "σε" | "στον" | "στις" | "στους" | "στα"
            ) {
                tokens.push(Token::Preposition(PrepRole::In));
            } else if word == "με" {
                tokens.push(Token::Preposition(PrepRole::With));
            } else if word == "για" {
                tokens.push(Token::Preposition(PrepRole::About));
            } else if word == "και" || word == "κι" {
                tokens.push(Token::Conjunction);
            } else if let Some(&verb_id) = self.verb_dict.get(word.as_str()) {
                tokens.push(Token::Verb(ActionType::from(verb_id)));
            } else if let Some(adj_id) = self.match_adjective_stem(&word) {
                tokens.push(Token::Adjective(adj_id));
            } else if self.noun_dict.contains_key(word.as_str()) {
                tokens.push(Token::Noun(word));
            } else if self.fillers.contains(&word) {
                continue;
            } else {
                // Fallback catch for unknown tokens to evaluate down the pipeline
                tokens.push(Token::Noun(word));
            }
        }
        debug!(?tokens, "Lexical analysis complete");
        tokens
    }

    fn parse_command_rule(&self, stream: &mut TokenStream) -> Option<ASTNode> {
        // Rule: <Command> ::= <Direction>
        if let Some(Token::Direction(dir)) = stream.peek() {
            let d = *dir;
            stream.next();
            return Some(ASTNode::Direction(d));
        }

        // Rule: <Comamnd> ::= <Verb> <NounPhraseList> [ <PrepPhrase> ]
        if let Some(Token::Verb(action)) = stream.next() {
            if action == ActionType::Go {
                if let Some(Token::Direction(dir)) = stream.peek() {
                    let d = *dir;
                    stream.next();
                    return Some(ASTNode::Direction(d));
                }
            }

            let mut direct_objects = Vec::new();
            let mut prep_phrase = None;

            self.parse_noun_phrase_list(stream, &mut direct_objects);

            while let Some(Token::Preposition(role)) = stream.peek() {
                let current_role = role.clone();
                stream.next();
                if let Some(prep_obj_node) = self.parse_noun_phrase_element(stream) {
                    if action == ActionType::Talk && current_role == PrepRole::In {
                        prep_phrase = Some(Box::new(ASTNode::PrepositionPhrase {
                            role: current_role,
                            object: Box::new(prep_obj_node),
                        }))
                    } else if action == ActionType::Talk && current_role == PrepRole::About {
                        direct_objects.push(prep_obj_node);
                    } else {
                        prep_phrase = Some(Box::new(ASTNode::PrepositionPhrase {
                            role: current_role,
                            object: Box::new(prep_obj_node),
                        }))
                    }
                }
            }
            if action == ActionType::Talk && prep_phrase.is_none() && !direct_objects.is_empty() {
                let npc_node = direct_objects.remove(0);
                prep_phrase = Some(Box::new(ASTNode::PrepositionPhrase {
                    role: PrepRole::In,
                    object: Box::new(npc_node),
                }))
            }

            return Some(ASTNode::Command {
                verb: action,
                direct_objects,
                prep_phrase,
            });
        }
        None
    }

    #[instrument(skip(self), level = "debug")]
    pub fn parse_to_ast(&self, input: &str) -> Vec<ASTNode> {
        debug!(input, "Initializing syntax grammar validation pass");
        let tokens = self.tokenize(input);
        let mut stream = TokenStream::new(tokens);
        let mut ast_nodes = Vec::new();
        while stream.peek().is_some() {
            if let Some(ast) = self.parse_command_rule(&mut stream) {
                ast_nodes.push(ast);
            } else {
                warn!(
                    input,
                    "Grammar validation failed or conversational noise encountered. Skipping token."
                );
            }
        }
        debug!("Generated AST:\n{:#?}", ast_nodes);
        ast_nodes
    }

    fn parse_noun_phrase_element(&self, stream: &mut TokenStream) -> Option<ASTNode> {
        match stream.peek() {
            Some(Token::All) => {
                stream.next();
                Some(ASTNode::All)
            }
            Some(Token::Adjective(_)) | Some(Token::Noun(_)) => {
                let mut adjective = None;
                if let Some(Token::Adjective(adj_id)) = stream.peek() {
                    adjective = Some(*adj_id);
                    stream.next();
                }
                if let Some(Token::Noun(noun_text)) = stream.next() {
                    Some(ASTNode::NounPhrase {
                        adjective,
                        noun_text,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn parse_noun_phrase_list(&self, stream: &mut TokenStream, list: &mut Vec<ASTNode>) {
        if let Some(element) = self.parse_noun_phrase_element(stream) {
            list.push(element);
            // Chaining clause handling: [ "και" <NounPhraseList> ]
            if let Some(Token::Conjunction) = stream.peek() {
                stream.next();
                self.parse_noun_phrase_list(stream, list);
            }
        }
    }

    // Translate the AST into a semantic Command
    #[instrument(skip(self, world), level = "debug")]
    pub fn resolve_command(&self, ast: ASTNode, world: &WorldState) -> Command {
        debug!(
            ?ast,
            "Initiating semantic resolution pass against game world entities"
        );
        let command = match ast {
            ASTNode::Direction(dir) => Command {
                verb: ActionType::Go,
                targets: vec![Target::Direction(dir)],
                prep_target: Target::None,
                prep_role: PrepRole::None,
            },
            ASTNode::Command {
                verb,
                direct_objects,
                prep_phrase,
            } => {
                let mut targets = Vec::new();
                let mut prep_target = Target::None;
                let mut prep_role = PrepRole::None;
                for node in direct_objects {
                    match node {
                        ASTNode::All => {
                            let all_ids = world.image.objects.keys().copied().collect();
                            targets.push(Target::All(all_ids));
                        }
                        ASTNode::NounPhrase {
                            adjective,
                            noun_text,
                        } => {
                            targets
                                .push(self.resolve_dictionary_match(world, &noun_text, adjective));
                        }
                        _ => {}
                    }
                }
                if let Some(boxed_prep) = prep_phrase {
                    if let ASTNode::PrepositionPhrase { role, object } = *boxed_prep {
                        prep_role = role;
                        match *object {
                            ASTNode::All => {
                                let all_ids = world.image.objects.keys().copied().collect();
                                prep_target = Target::All(all_ids);
                            }
                            ASTNode::NounPhrase {
                                adjective,
                                noun_text,
                            } => {
                                prep_target =
                                    self.resolve_dictionary_match(world, &noun_text, adjective);
                            }
                            _ => {}
                        }
                    }
                }
                Command {
                    verb,
                    targets,
                    prep_target,
                    prep_role,
                }
            }
            _ => Command {
                verb: ActionType::Look,
                targets: Vec::new(),
                prep_target: Target::None,
                prep_role: PrepRole::None,
            },
        };
        debug!(?command.targets, ?command.prep_target, "Semantic validation complete");
        command
    }

    fn match_adjective_stem(&self, token: &str) -> Option<AdjectiveId> {
        for (stem, ids) in &self.adj_dict {
            if token.starts_with(stem) {
                return ids.first().copied();
            }
        }
        None
    }

    fn resolve_dictionary_match(
        &self,
        world: &WorldState,
        noun_word: &str,
        adj_id: Option<AdjectiveId>,
    ) -> Target {
        let Some(global_candidates) = self.noun_dict.get(noun_word) else {
            return Target::None;
        };

        // Filter the pre-matched noun candidates by their adjective property, if an adjective was specified
        let mut candidates = Vec::new();
        for &obj_id in global_candidates {
            if candidates.contains(&obj_id) {
                continue;
            }
            if let Some(obj) = world.image.objects.get(&obj_id) {
                if let Some(required_adj) = adj_id {
                    if obj.get_property(Property::Adjective).as_int() == Some(required_adj.0 as i32)
                    {
                        candidates.push(obj_id);
                    }
                } else {
                    candidates.push(obj_id);
                }
            }
        }

        // Determine if the player explicitly used a plural version of the noun text
        let used_plural_form = global_candidates.iter().any(|&id| {
            if let Some(obj) = world.image.objects.get(&id) {
                obj.names_plural
                    .values()
                    .any(|&sid| strip_accents(&world.get_text(sid).to_lowercase()) == noun_word)
            } else {
                false
            }
        });

        match (used_plural_form, candidates.len()) {
            (_, 0) => Target::None,
            (true, _) => Target::All(candidates),
            (false, 1) => Target::Single(candidates[0]),
            (false, _) => Target::Ambiguous(candidates), // Let the VM narrow down by location scope
        }
    }
}
