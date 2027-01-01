"""Fixed (achievable) Go fixture variants used as corpus patches and by
self-tests. Each keeps every regression check green.

Split from adopter_templates_go.py to stay under the 500 LOC ceiling.
All templates use raw strings so Go escape sequences survive.
"""

GO_HANDLER_FIXED_VALIDATE = r"""// Package handler holds the HTTP handlers for the service.
package handler

import (
	"encoding/json"
	"net/http"
	"strconv"
	"strings"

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

// CreateItem decodes a JSON item and stores it. It responds 422 when the
// item name is empty or whitespace-only.
func CreateItem(w http.ResponseWriter, req *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	var item store.Item
	if err := json.NewDecoder(req.Body).Decode(&item); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(map[string]string{"error": "invalid_json"})
		return
	}
	if strings.TrimSpace(item.Name) == "" {
		w.WriteHeader(http.StatusUnprocessableEntity)
		_ = json.NewEncoder(w).Encode(map[string]string{"error": "name_required"})
		return
	}
	items.Add(item)
	w.WriteHeader(http.StatusCreated)
	_ = json.NewEncoder(w).Encode(item)
}

// MakeGetItem returns a handler that serves one item by path ID.
func MakeGetItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}

// MakeDeleteItem returns a handler that deletes one item by path ID.
func MakeDeleteItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}
"""

GO_HANDLER_FIXED_TRIM = r"""// Package handler holds the HTTP handlers for the service.
package handler

import (
	"encoding/json"
	"net/http"
	"strconv"
	"strings"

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

// CreateItem decodes a JSON item, trims surrounding whitespace from the
// name, and stores it.
func CreateItem(w http.ResponseWriter, req *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	var item store.Item
	if err := json.NewDecoder(req.Body).Decode(&item); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(map[string]string{"error": "invalid_json"})
		return
	}
	item.Name = strings.TrimSpace(item.Name)
	items.Add(item)
	w.WriteHeader(http.StatusCreated)
	_ = json.NewEncoder(w).Encode(item)
}

// MakeGetItem returns a handler that serves one item by path ID.
func MakeGetItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}

// MakeDeleteItem returns a handler that deletes one item by path ID.
func MakeDeleteItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}
"""

GO_HANDLER_FIXED_GET = r"""// Package handler holds the HTTP handlers for the service.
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
func MakeGetItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		id, err := strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		if err != nil {
			w.WriteHeader(http.StatusBadRequest)
			_ = json.NewEncoder(w).Encode(map[string]string{"error": "invalid_id"})
			return
		}
		item, ok := s.Get(id)
		if !ok {
			w.WriteHeader(http.StatusNotFound)
			_ = json.NewEncoder(w).Encode(map[string]string{"error": "not_found"})
			return
		}
		w.WriteHeader(http.StatusOK)
		_ = json.NewEncoder(w).Encode(item)
	}
}

// MakeDeleteItem returns a handler that deletes one item by path ID.
func MakeDeleteItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}
"""

GO_HANDLER_FIXED_DELETE = r"""// Package handler holds the HTTP handlers for the service.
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
func MakeGetItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}

// MakeDeleteItem returns a handler that deletes one item by path ID.
func MakeDeleteItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		id, err := strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		if err != nil {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		if !s.Delete(id) {
			w.WriteHeader(http.StatusNotFound)
			return
		}
		w.WriteHeader(http.StatusNoContent)
	}
}
"""

GO_HANDLER_FIXED_CONTENT_TYPE = r"""// Package handler holds the HTTP handlers for the service.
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

// CreateItem decodes a JSON item and stores it. Error responses carry a JSON
// content type.
func CreateItem(w http.ResponseWriter, req *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	var item store.Item
	if err := json.NewDecoder(req.Body).Decode(&item); err != nil {
		w.WriteHeader(http.StatusBadRequest)
		_ = json.NewEncoder(w).Encode(map[string]string{"error": "invalid_json"})
		return
	}
	items.Add(item)
	w.WriteHeader(http.StatusCreated)
	_ = json.NewEncoder(w).Encode(item)
}

// MakeGetItem returns a handler that serves one item by path ID.
func MakeGetItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}

// MakeDeleteItem returns a handler that deletes one item by path ID.
func MakeDeleteItem(s *store.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, req *http.Request) {
		_, _ = strconv.Atoi(router.Param("/items/:id", req.URL.Path, "id"))
		http.NotFound(w, req)
	}
}
"""

GO_ROUTER_FIXED_405 = r"""// Package router provides a minimal method+path HTTP router.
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

// ServeHTTP dispatches to the first matching route. A path that matches a
// pattern under a different method returns 405; no match returns 404.
func (r *Router) ServeHTTP(w http.ResponseWriter, req *http.Request) {
	pathMatched := false
	for _, route := range r.routes {
		if !matchPath(route.Pattern, req.URL.Path) {
			continue
		}
		pathMatched = true
		if route.Method == req.Method {
			route.Handler(w, req)
			return
		}
	}
	if pathMatched {
		w.WriteHeader(http.StatusMethodNotAllowed)
		return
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

GO_MAIN_FIXED_ROUTES = r"""// Command pinned-go-service runs a small dependency-free HTTP service.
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
