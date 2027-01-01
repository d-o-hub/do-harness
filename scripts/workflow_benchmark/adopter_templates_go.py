"""Pinned adopter fixture templates: the Go `pinned-go-service` project.

A dependency-free Go HTTP service with a real ``go test`` suite, split into
``regression`` (previously passing checks) and per-case target tests so an
independent grader can test target behavior and regression preservation
separately. Regenerating reproduces the committed tree byte-for-byte.

All templates use raw strings so Go escape sequences (\\n, \\t) survive.
"""

GO_MOD = r"""module pinned-go-service

go 1.23
"""

GO_MAIN = r"""// Command pinned-go-service runs a small dependency-free HTTP service.
package main

import (
	"flag"
	"fmt"
	"net/http"

	"pinned-go-service/internal/handler"
	"pinned-go-service/internal/router"
	"pinned-go-service/internal/store"
)

func main() {
	addr := flag.String("addr", ":8080", "listen address")
	flag.Parse()
	st := store.New()
	r := router.New()
	r.Handle("GET", "/health", handler.Health)
	r.Handle("GET", "/items", handler.ListItems)
	r.Handle("POST", "/items", handler.CreateItem)
	r.Handle("GET", "/items/:id", handler.MakeGetItem(st))
	r.Handle("DELETE", "/items/:id", handler.MakeDeleteItem(st))
	fmt.Printf("listening on %s\n", *addr)
	if err := http.ListenAndServe(*addr, r); err != nil {
		panic(err)
	}
}
"""

GO_ROUTER = r"""// Package router provides a minimal method+path HTTP router.
package router

import (
	"net/http"
	"strings"
)

// Route pairs an HTTP method and path pattern with a handler.
type Route struct {
	Method  string
	Pattern string
	Handler http.HandlerFunc
}

// Router dispatches requests to registered routes.
type Router struct {
	routes []Route
}

// New returns an empty Router.
func New() *Router {
	return &Router{}
}

// Handle registers a handler for the given method and path pattern.
func (r *Router) Handle(method, pattern string, h http.HandlerFunc) {
	r.routes = append(r.routes, Route{Method: method, Pattern: pattern, Handler: h})
}

// ServeHTTP dispatches to the first matching route or returns 404.
// Baseline gap: a known path with the wrong method returns 404 instead of 405.
func (r *Router) ServeHTTP(w http.ResponseWriter, req *http.Request) {
	for _, route := range r.routes {
		if route.Method == req.Method && matchPath(route.Pattern, req.URL.Path) {
			route.Handler(w, req)
			return
		}
	}
	http.NotFound(w, req)
}

// matchPath reports whether the request path matches the pattern. A pattern
// segment starting with ":" captures a single path segment.
func matchPath(pattern, path string) bool {
	pp := strings.Split(strings.Trim(pattern, "/"), "/")
	sp := strings.Split(strings.Trim(path, "/"), "/")
	if len(pp) != len(sp) {
		return false
	}
	for i := range pp {
		if strings.HasPrefix(pp[i], ":") {
			continue
		}
		if pp[i] != sp[i] {
			return false
		}
	}
	return true
}

// Param extracts a named path parameter captured by a ":" segment.
func Param(pattern, path, name string) string {
	pp := strings.Split(strings.Trim(pattern, "/"), "/")
	sp := strings.Split(strings.Trim(path, "/"), "/")
	for i := range pp {
		if pp[i] == ":"+name && i < len(sp) {
			return sp[i]
		}
	}
	return ""
}
"""

GO_HANDLER = r"""// Package handler holds the HTTP handlers for the service.
package handler

import (
	"encoding/json"
	"net/http"
	"strconv"

	"pinned-go-service/internal/router"
	"pinned-go-service/internal/store"
)

var items = store.New()

// Health responds with a static OK status.
func Health(w http.ResponseWriter, _ *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	_ = json.NewEncoder(w).Encode(map[string]string{"status": "ok"})
}

// ListItems returns all stored items as JSON.
func ListItems(w http.ResponseWriter, _ *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	_ = json.NewEncoder(w).Encode(items.All())
}

// CreateItem decodes a JSON item and stores it.
// Baseline gaps: name is not validated (empty names accepted), names are not
// trimmed, and error responses use http.Error (text/plain content type).
func CreateItem(w http.ResponseWriter, req *http.Request) {
	var item store.Item
	if err := json.NewDecoder(req.Body).Decode(&item); err != nil {
		http.Error(w, `{"error":"invalid_json"}`, http.StatusBadRequest)
		return
	}
	items.Add(item)
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusCreated)
	_ = json.NewEncoder(w).Encode(item)
}

// MakeGetItem returns a handler that serves one item by path ID.
// Baseline gap: always returns 404 regardless of whether the item exists.
func MakeGetItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}

// MakeDeleteItem returns a handler that deletes one item by path ID.
// Baseline gap: always returns 404 without deleting anything.
func MakeDeleteItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}
"""

GO_STORE = r"""// Package store provides a simple in-memory item store.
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
"""
