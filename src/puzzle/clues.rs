use std::{borrow::Cow, cmp::Ordering, error::Error};

use crate::{
    puzzle::input,
    types::{BLANK_CELL, ClueInfo, CluesInfo, Direction, PuzzleState, Words},
};

impl CluesInfo {
    pub fn get_clues_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self)
    }

    pub fn get_clue_info(&self, clue_number: u8, direction: Direction) -> Option<&ClueInfo> {
        match direction {
            Direction::Across => self.across.get(&clue_number),
            Direction::Down => self.down.get(&clue_number),
        }
    }

    pub fn get_mut_clue_info(
        &mut self,
        clue_number: u8,
        direction: Direction,
    ) -> Option<&mut ClueInfo> {
        match direction {
            Direction::Across => self.across.get_mut(&clue_number),
            Direction::Down => self.down.get_mut(&clue_number),
        }
    }
}

impl PuzzleState {
    pub(crate) fn parse_clue_input<'a>(&self, input: &'a str) -> Option<(u8, Option<&'a str>)> {
        let count = input.chars().take_while(char::is_ascii_digit).count();

        if count == 0 {
            return None;
        }

        let first_word = &input[0..count];
        let second_word = input[count..].trim();

        // Means that the user is trying to reveal a clue by cluenumber, not solve a clue
        if first_word == "7"
            && !second_word.is_empty()
            && second_word.chars().all(|c| c.is_ascii_digit())
        {
            return None;
        }

        let clue_number = first_word.parse::<u8>().ok().filter(|num| {
            self.clues_info.across.contains_key(num) || self.clues_info.down.contains_key(num)
        })?;

        let guess = (!second_word.is_empty()).then_some(second_word);

        Some((clue_number, guess))
    }

    fn is_clue_solved(&self, number: u8, direction: Direction) -> bool {
        let clue_info = self
            .clues_info
            .get_clue_info(number, direction)
            .expect("Clue number not found in clues");

        match direction {
            Direction::Across => self.puzzle.grid.blank[clue_info.y]
                [clue_info.x..(clue_info.x + clue_info.length)]
                .chars()
                .zip(
                    self.puzzle.grid.solution[clue_info.y]
                        [clue_info.x..(clue_info.x + clue_info.length)]
                        .chars(),
                )
                .all(|(blank_char, solution_char)| blank_char == solution_char),
            Direction::Down => self
                .puzzle
                .grid
                .blank
                .iter()
                .skip(clue_info.y)
                .take(clue_info.length)
                .map(|row| row.as_bytes()[clue_info.x] as char)
                .zip(
                    self.puzzle
                        .grid
                        .solution
                        .iter()
                        .skip(clue_info.y)
                        .take(clue_info.length)
                        .map(|row| row.as_bytes()[clue_info.x] as char),
                )
                .all(|(blank_char, solution_char)| blank_char == solution_char),
        }
    }

    pub(crate) fn get_clue_so_far(
        &self,
        number: u8,
        direction: Direction,
    ) -> (Cow<'_, str>, Cow<'_, str>) {
        let clue_info = self
            .clues_info
            .get_clue_info(number, direction)
            .expect("Clue number not found in clues");

        let mut word_so_far: Cow<'_, str> = match direction {
            Direction::Across => Cow::Borrowed(
                &self.puzzle.grid.blank[clue_info.y][clue_info.x..(clue_info.x + clue_info.length)],
            ),
            Direction::Down => self
                .puzzle
                .grid
                .blank
                .iter()
                .skip(clue_info.y)
                .take(clue_info.length)
                .map(|row| row.as_bytes()[clue_info.x] as char)
                .collect(),
        };
        let solution_word: Cow<'_, str> = match direction {
            Direction::Across => Cow::Borrowed(
                &self.puzzle.grid.solution[clue_info.y]
                    [clue_info.x..(clue_info.x + clue_info.length)],
            ),
            Direction::Down => self
                .puzzle
                .grid
                .solution
                .iter()
                .skip(clue_info.y)
                .take(clue_info.length)
                .map(|row| row.as_bytes()[clue_info.x] as char)
                .collect(),
        };

        let mut changed = false;
        let mapped_to_blank = word_so_far
            .chars()
            .zip(solution_word.chars())
            .map(|(wsf, sw)| {
                if wsf != sw && wsf != BLANK_CELL {
                    changed = true;
                    BLANK_CELL
                } else {
                    wsf
                }
            })
            .collect();

        if changed {
            word_so_far = mapped_to_blank;
        }

        (word_so_far, solution_word)
    }

    pub(crate) fn select_clue(
        &self,
        number: u8,
        guess: Option<&str>,
    ) -> Result<(Direction, &ClueInfo), Box<dyn Error>> {
        let across_clue = self.clues_info.across.get(&number);
        let down_clue = self.clues_info.down.get(&number);

        match (across_clue, down_clue) {
            (Some(clue), None) => return Ok((Direction::Across, clue)),
            (None, Some(clue)) => return Ok((Direction::Down, clue)),
            (None, None) => {
                return Err("Clue number not found in either across or down clues".into());
            }
            (Some(_), Some(_)) => {
                // Move onto seeing if one of the clues are already solved
            }
        }

        let a_clue = across_clue.expect("Across clue should be Some by this point");
        let d_clue = down_clue.expect("Down clue should be Some by this point");

        // update_clues_status will update all clues as needed
        match (a_clue.solved, d_clue.solved) {
            (true, false) => return Ok((Direction::Down, d_clue)),
            (false, true) => return Ok((Direction::Across, a_clue)),
            (true, true) => return Err("Both across and down clues are already solved.".into()),
            (false, false) => {
                // Move onto checking actual guess
            }
        }

        let (a_word_so_far, a_solution_word) = self.get_clue_so_far(number, Direction::Across);
        let (d_word_so_far, d_solution_word) = self.get_clue_so_far(number, Direction::Down);

        let a_blanks = a_word_so_far.chars().filter(|c| *c == BLANK_CELL).count();
        let d_blanks = d_word_so_far.chars().filter(|c| *c == BLANK_CELL).count();

        if a_blanks == 1 && d_blanks == 1 && a_word_so_far.starts_with(BLANK_CELL) {
            // default to across if only the corner letter is left
            return Ok((Direction::Across, a_clue));
        }

        if let Some(guess) = guess {
            let a_interweave_count = a_blanks == guess.len()
            // Only interweave the guess if the guess is not the full length of the clue
            // In that case just use the guess
                && guess.len() != a_clue.length;
            let d_interweave_count = d_blanks == guess.len() && guess.len() != d_clue.length;

            let mut a_guess_len = guess.len();
            let mut d_guess_len = guess.len();

            let mut a_should_interweave = false;
            let mut d_should_interweave = false;

            // Guess can possibly be interweaved to get the an actual guess if it is less than the
            // needed length
            match (a_interweave_count, d_interweave_count) {
                (true, false) => {
                    a_guess_len = a_clue.length;
                    a_should_interweave = true;
                }
                (false, true) => {
                    d_guess_len = d_clue.length;
                    d_should_interweave = true;
                }
                (false, false) => {
                    // Move on, but don't modify a_guess or d_guess,
                    // since they can't be interweaved
                }
                (true, true) => {
                    // Check for closeness
                    // Use interweaved guesses once they both have same length
                    a_guess_len = a_clue.length;
                    d_guess_len = d_clue.length;
                    a_should_interweave = true;
                    d_should_interweave = true;
                }
            }

            match (a_guess_len == a_clue.length, d_guess_len == d_clue.length) {
                (true, false) => return Ok((Direction::Across, a_clue)),
                (false, true) => return Ok((Direction::Down, d_clue)),
                (false, false) => {
                    if !a_interweave_count && !d_interweave_count {
                        return Err(
                            "Your guess does not match the length of either across or down clues."
                                .into(),
                        );
                    }
                    // Continue to check for closeness
                }
                (true, true) => {
                    // Check which one is closer to the actual answer
                }
            }

            // Only by this point do we actually need to calculate the interweaved guess
            let mut a_guess: Cow<str> = Cow::Borrowed(guess);
            let mut d_guess: Cow<str> = Cow::Borrowed(guess);

            if a_should_interweave {
                a_guess = Cow::Owned(interweave_guess(&a_word_so_far, guess));
            }
            if d_should_interweave {
                d_guess = Cow::Owned(interweave_guess(&d_word_so_far, guess));
            }

            // Count wrong letters instead
            let across_wrong_letters = a_guess
                .chars()
                .zip(a_solution_word.chars())
                .filter(|(guess, solution)| !guess.eq_ignore_ascii_case(solution))
                .count();
            let down_wrong_letters = d_guess
                .chars()
                .zip(d_solution_word.chars())
                .filter(|(guess, solution)| !guess.eq_ignore_ascii_case(solution))
                .count();

            match across_wrong_letters.cmp(&down_wrong_letters) {
                // It's more likely across
                Ordering::Less => return Ok((Direction::Across, a_clue)),
                // It's more likely down
                Ordering::Greater => return Ok((Direction::Down, d_clue)),
                Ordering::Equal => {
                    // If there are no wrong letters,
                    // Both clues can work, just default to across
                    if across_wrong_letters == 0 && down_wrong_letters == 0 {
                        return Ok((Direction::Across, a_clue));
                    }
                    // Continue to ask the user for direction choice
                }
            }
        }

        println!(
            "Clue number {number} exists in both across and down clues. Please choose clue direction:"
        );
        println!("1. Across clue");
        println!("2. Down clue");

        let choice: Direction = input()?;

        match choice {
            Direction::Across => Ok((Direction::Across, a_clue)),
            Direction::Down => Ok((Direction::Down, d_clue)),
        }
    }

    fn update_clue_status(
        &mut self,
        new_solves: &mut Vec<(u8, Direction)>,
        clue_number: u8,
        direction: Direction,
    ) {
        // println!("Checking clue {clue_number} in direction {direction:?}");
        if self.is_clue_solved(clue_number, direction) {
            let clue_info = self
                .clues_info
                .get_mut_clue_info(clue_number, direction)
                .expect("Will always exist");

            if clue_info.solved {
                clue_info.new_solve = false;
            } else {
                // New solve
                clue_info.solved = true;
                clue_info.new_solve = true;
                new_solves.push((clue_number, direction));
            }
        } else if self
            .clues_info
            .get_clue_info(clue_number, direction)
            .expect("Will always exist")
            .solved
        {
            let clue_info = self
                .clues_info
                .get_mut_clue_info(clue_number, direction)
                .expect("Will always exist");
            clue_info.solved = false;
            clue_info.new_solve = false;
        }
    }

    pub fn update_words(&mut self, updated_clue: Option<(u8, Direction)>) {
        match updated_clue {
            None => {
                for (clue_number, clue_info) in &self.clues_info.across {
                    if clue_info.solved {
                        continue;
                    }
                    let (word_so_far, full_word) =
                        self.get_clue_so_far(*clue_number, Direction::Across);
                    // Get unsolved letters only
                    let partial_word: String = word_so_far
                        .chars()
                        .zip(full_word.chars())
                        .filter(|(wsf, fw)| wsf != fw)
                        .map(|(_, fw)| fw)
                        .collect();
                    let full_word = full_word.to_string();
                    let partial_length = partial_word.len();
                    let full_length = full_word.len();

                    let partial_words = self.words.entry(partial_length).or_insert_with(Words::new);
                    partial_words
                        .partial
                        .insert((*clue_number, Direction::Across), partial_word);

                    let full_words = self.words.entry(full_length).or_insert_with(Words::new);
                    full_words
                        .full
                        .insert((*clue_number, Direction::Across), full_word.to_string());
                }
                for (clue_number, clue_info) in &self.clues_info.down {
                    if clue_info.solved {
                        continue;
                    }
                    let (word_so_far, full_word) =
                        self.get_clue_so_far(*clue_number, Direction::Down);
                    let partial_word: String = word_so_far
                        .chars()
                        .zip(full_word.chars())
                        .filter(|(wsf, fw)| wsf != fw)
                        .map(|(_, fw)| fw)
                        .collect();
                    let full_word = full_word.to_string();
                    let partial_length = partial_word.len();
                    let full_length = full_word.len();

                    let partial_words = self.words.entry(partial_length).or_insert_with(Words::new);
                    partial_words
                        .partial
                        .insert((*clue_number, Direction::Down), partial_word);

                    let full_words = self.words.entry(full_length).or_insert_with(Words::new);
                    full_words
                        .full
                        .insert((*clue_number, Direction::Down), full_word.to_string());
                }
            }
            Some((clue_number, direction)) => {
                // If fully solved, remove the k-v pair from both partial and full
                // Search through all the partial hasmaps with length less than clue
                let clue_info = self
                    .clues_info
                    .get_clue_info(clue_number, direction)
                    .unwrap();
                let length = clue_info.length;
                match clue_info.solved {
                    true => {
                        let full_entry = self.words.get_mut(&length).unwrap();
                        full_entry.full.remove(&(clue_number, direction));

                        for i in 1..length + 1 {
                            let partial_entry = self.words.get_mut(&i);
                            if partial_entry.is_none() {
                                continue;
                            }
                            let partial_entry = partial_entry.unwrap();
                            if partial_entry
                                .partial
                                .remove(&(clue_number, direction))
                                .is_some()
                            {
                                return;
                            }
                        }
                    }
                    // Only remove original partial entry, and add new partial entry
                    false => {
                        for i in 1..length + 1 {
                            let partial_entry = self.words.get_mut(&i);
                            if partial_entry.is_none() {
                                continue;
                            }
                            let partial_entry = partial_entry.unwrap();
                            if partial_entry
                                .partial
                                .remove(&(clue_number, direction))
                                .is_some()
                            {
                                break;
                            }
                        }

                        let (word_so_far, full_word) = self.get_clue_so_far(clue_number, direction);
                        let partial_word: String = word_so_far
                            .chars()
                            .zip(full_word.chars())
                            .filter(|(wsf, fw)| wsf != fw)
                            .map(|(_, fw)| fw)
                            .collect();
                        let partial_length = partial_word.len();

                        let partial_words =
                            self.words.entry(partial_length).or_insert_with(Words::new);
                        partial_words
                            .partial
                            .insert((clue_number, direction), partial_word);
                    }
                }
            }
        }
    }

    pub fn guess_clue_from_input(&self, guess: &str) -> Option<(u8, Direction)> {
        let length = guess.len();
        let entry = self.words.get(&length)?;

        let mut best_guess: Option<(u8, Direction)> = None;
        let mut best_guess_score = usize::MAX;

        for (k, v) in entry.partial.iter() {
            if guess.eq_ignore_ascii_case(v) {
                return Some(*k);
            }
            let score = v
                .chars()
                .zip(guess.chars())
                .filter(|(v_ch, g_ch)| !v_ch.eq_ignore_ascii_case(g_ch))
                .count();
            if score < best_guess_score {
                best_guess_score = score;
                best_guess = Some(*k);
            }
        }
        for (k, v) in entry.full.iter() {
            if guess.eq_ignore_ascii_case(v) {
                return Some(*k);
            }
            let score = v
                .chars()
                .zip(guess.chars())
                .filter(|(v_ch, g_ch)| !v_ch.eq_ignore_ascii_case(g_ch))
                .count();
            if score < best_guess_score {
                best_guess_score = score;
                best_guess = Some(*k);
            }
        }
        best_guess
    }

    pub(crate) fn update_clues_status(
        &mut self,
        new_solves: &mut Vec<(u8, Direction)>,
        across_clue_keys: &[u8],
        down_clue_keys: &[u8],
        updated_clue: Option<(u8, Direction)>,
    ) {
        new_solves.clear();

        if let Some(updated_clue) = updated_clue {
            let (clue_number, direction) = updated_clue;

            let coords = {
                let clue_info = self
                    .clues_info
                    .get_clue_info(clue_number, direction)
                    .expect("Should always exist");
                let (cx, cy, length) = (clue_info.x, clue_info.y, clue_info.length);
                (0..length).map(move |i| match direction {
                    Direction::Across => (cx + i, cy),
                    Direction::Down => (cx, cy + i),
                })
            };

            // Check actual clue
            self.update_clue_status(new_solves, clue_number, direction);
            self.update_words(Some((clue_number, direction)));

            // Check only clues for other direction
            let alternate_idx = match direction {
                Direction::Across => 1,
                Direction::Down => 0,
            };
            let alternate_direction = direction.alternate();

            for (x, y) in coords {
                if let Some(possible_clues) = &self.intersections[y][x]
                    && self.puzzle.grid.blank[y].as_bytes()[x] != BLANK_CELL as u8
                    // Clue is not the default one
                    && possible_clues[alternate_idx] != u8::default()
                {
                    let alternate_clue_number = possible_clues[alternate_idx];
                    self.update_clue_status(new_solves, alternate_clue_number, alternate_direction);

                    self.update_words(Some((alternate_clue_number, alternate_direction)));
                }
            }

            return;
        }

        for clue_num in across_clue_keys {
            self.update_clue_status(new_solves, *clue_num, Direction::Across);
        }

        for clue_num in down_clue_keys {
            self.update_clue_status(new_solves, *clue_num, Direction::Down);
        }
    }

    pub fn display_clue(&self, clue_number: u8, direction: Direction) -> String {
        let clue_info = match direction {
            Direction::Across => self
                .clues_info
                .across
                .get(&clue_number)
                .expect("Clue number will always be valid"),
            Direction::Down => self
                .clues_info
                .down
                .get(&clue_number)
                .expect("Clue number will always be valid"),
        };

        let clues = match direction {
            Direction::Across => &self.puzzle.clues.across,
            Direction::Down => &self.puzzle.clues.down,
        };

        let clue_text = clues
            .get(u16::from(clue_number))
            .expect("Clue number will always be valid");

        let (_, solution_word) = self.get_clue_so_far(clue_number, direction);

        if self.args.show_clue_length {
            format!("{clue_number}. {clue_text}, {direction}. `{solution_word}`")
        } else {
            format!(
                "{}. {} ({}), {}. `{solution_word}`",
                clue_number, clue_text, clue_info.length, direction
            )
        }
    }
}

pub fn interweave_guess(word_so_far: &str, guess: &str) -> String {
    let mut interweaved = String::new();

    let mut guess = guess.chars();

    for ch in word_so_far.chars() {
        if ch == BLANK_CELL {
            interweaved.push(
                guess
                    .next()
                    .expect("guess length should be the same count as the blank cells"),
            );
        } else {
            interweaved.push(ch);
        }
    }

    interweaved
}
