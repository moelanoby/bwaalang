#[derive(Debug, Clone, PartialEq)]
pub struct PackedTrits {
    data: Vec<u16>,
    length: usize,
}

impl PackedTrits {
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            length: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.length
    }

    pub fn push(&mut self, value: u8) {
        if value > 2 {
            panic!("Trit value must be 0, 1, or 2");
        }

        let block_index = self.length / 10;
        let trit_offset = self.length % 10;

        if block_index >= self.data.len() {
            self.data.push(0);
        }

        let power_of_3 = 3u16.pow(trit_offset as u32);
        self.data[block_index] += (value as u16) * power_of_3;
        self.length += 1;
    }

    pub fn get(&self, index: usize) -> u8 {
        if index >= self.length {
            panic!("Index out of bounds");
        }

        let block_index = index / 10;
        let trit_offset = index % 10;
        let block = self.data[block_index];
        let power_of_3 = 3u16.pow(trit_offset as u32);

        ((block / power_of_3) % 3) as u8
    }

    pub fn set(&mut self, index: usize, value: u8) {
        if index >= self.length {
            panic!("Index out of bounds");
        }
        if value > 2 {
            panic!("Trit value must be 0, 1, or 2");
        }

        let block_index = index / 10;
        let trit_offset = index % 10;
        let power_of_3 = 3u16.pow(trit_offset as u32);

        let block = self.data[block_index];
        let current_trit = (block / power_of_3) % 3;

        self.data[block_index] = block - (current_trit * power_of_3) + ((value as u16) * power_of_3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_and_get() {
        let mut trits = PackedTrits::new();
        // 22 values to cross multiple u16 blocks (10 per block)
        let values = vec![
            0, 1, 2, 1, 0, 2, 2, 1, 0, 1, // Block 0
            2, 2, 0, 1, 1, 0, 2, 1, 0, 2, // Block 1
            1, 0                          // Block 2
        ];

        for &v in &values {
            trits.push(v);
        }

        assert_eq!(trits.len(), 22);
        assert_eq!(trits.data.len(), 3); // ceil(22/10) = 3

        for (i, &v) in values.iter().enumerate() {
            assert_eq!(trits.get(i), v);
        }
    }

    #[test]
    fn test_set() {
        let mut trits = PackedTrits::new();
        trits.push(0);
        trits.push(0);
        
        trits.set(0, 2);
        assert_eq!(trits.get(0), 2);
        
        trits.set(1, 1);
        assert_eq!(trits.get(1), 1);
    }

    #[test]
    #[should_panic]
    fn test_invalid_value() {
        let mut trits = PackedTrits::new();
        trits.push(3);
    }
}
