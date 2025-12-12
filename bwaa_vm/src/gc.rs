use std::collections::HashMap;
use bwaa_core::packed_trits::PackedTrits;
use bwaa_core::value::Function;
use num_bigint::BigInt;

// Colors for Tri-color marking
pub const COLOR_WHITE: u8 = 0;
pub const COLOR_GRAY: u8 = 1;
pub const COLOR_BLACK: u8 = 2;

#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    String(String),
    Function(Function),
    BigInt(BigInt),
}

pub struct Heap {
    pub objects: Vec<Option<Object>>,
    pub colors: PackedTrits,
    pub free_slots: Vec<usize>,
    pub bytes_allocated: usize,
    pub max_alloc: usize,
    pub gray_stack: Vec<usize>, // For traversing gray objects
}

impl Heap {
    pub fn new(max_alloc: usize) -> Self {
        Self {
            objects: Vec::new(),
            colors: PackedTrits::new(),
            free_slots: Vec::new(),
            bytes_allocated: 0,
            max_alloc,
            gray_stack: Vec::new(),
        }
    }

    pub fn alloc(&mut self, obj: Object) -> usize {
        // Check GC threshold (simple version)
        // if self.bytes_allocated > self.max_alloc { collect() } - To be implemented

        // Estimate size
        let size = match &obj {
            Object::String(s) => s.len(),
            Object::Function(_) => 100, // Rough estimate
            Object::BigInt(b) => b.bits() as usize / 8,
        };
        self.bytes_allocated += size;

        if let Some(idx) = self.free_slots.pop() {
            self.objects[idx] = Some(obj);
            // Ensure colors is large enough (it should be if we are reusing slot)
            // Reset color to White (0)
            self.colors.set(idx, COLOR_WHITE);
            idx
        } else {
            let idx = self.objects.len();
            self.objects.push(Some(obj));
            self.colors.push(COLOR_WHITE);
            idx
        }
    }

    pub fn get(&self, index: usize) -> Option<&Object> {
        self.objects.get(index).and_then(|o| o.as_ref())
    }
    
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Object> {
        self.objects.get_mut(index).and_then(|o| o.as_mut())
    }

    // Mark an object as reachable (Gray)
    pub fn mark(&mut self, index: usize) {
        if index >= self.objects.len() || self.objects[index].is_none() {
            return;
        }
        
        // If already Black or Gray, stop
        let color = self.colors.get(index);
        if color != COLOR_WHITE {
            return;
        }

        // Mark as Gray and push to stack for processing
        self.colors.set(index, COLOR_GRAY);
        self.gray_stack.push(index);
    }

    // Trace references (Gray -> Black)
    pub fn trace(&mut self) {
        while let Some(index) = self.gray_stack.pop() {
            // Mark as Black
            self.colors.set(index, COLOR_BLACK);
            
            // Trace children
            // Currently only Functions might have children (upvalues/constants if we had them)
            // But our Function struct owns its Chunk, which owns Constants (Values).
            // So we need to traverse the Chunk's constants if they refer to other Heap objects.
            // This requires Value to use Handles, which is the next refactor step.
            
            // Placeholder for traversing children:
            // let obj = self.objects[index].as_ref().unwrap();
            // match obj { ... }
        }
    }

    pub fn sweep(&mut self) {
        for i in 0..self.objects.len() {
            if self.objects[i].is_some() {
                let color = self.colors.get(i);
                if color == COLOR_WHITE {
                    // Unreachable, free it
                    self.objects[i] = None;
                    self.free_slots.push(i);
                    // We should also decrease bytes_allocated here
                } else {
                    // Reset to White for next cycle
                    self.colors.set(i, COLOR_WHITE);
                }
            }
        }
    }
}
