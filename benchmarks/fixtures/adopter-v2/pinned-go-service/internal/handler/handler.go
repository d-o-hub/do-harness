// Package handler holds the HTTP handlers for the service.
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
