// Package store provides a simple in-memory item store.
package store

import "sync"

// Item is a single stored record.
type Item struct {
	ID   int    `json:"id"`
	Name string `json:"name"`
}

// Store is a concurrency-safe in-memory item collection.
type Store struct {
	mu     sync.Mutex
	items  []Item
	nextID int
}

// New returns an empty Store.
func New() *Store {
	return &Store{nextID: 1}
}

// Add appends an item, assigning the next sequential ID.
func (s *Store) Add(item Item) Item {
	s.mu.Lock()
	defer s.mu.Unlock()
	item.ID = s.nextID
	s.nextID++
	s.items = append(s.items, item)
	return item
}

// All returns a copy of every stored item.
func (s *Store) All() []Item {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Item, len(s.items))
	copy(out, s.items)
	return out
}

// Get returns the item with the given ID and whether it was found.
func (s *Store) Get(id int) (Item, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, item := range s.items {
		if item.ID == id {
			return item, true
		}
	}
	return Item{}, false
}

// Delete removes the item with the given ID, reporting whether it existed.
func (s *Store) Delete(id int) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	for i, item := range s.items {
		if item.ID == id {
			s.items = append(s.items[:i], s.items[i+1:]...)
			return true
		}
	}
	return false
}
