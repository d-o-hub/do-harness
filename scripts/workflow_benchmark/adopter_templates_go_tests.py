"""Test suite template for the Go `pinned-go-service` fixture.

Split from adopter_templates_go.py to stay under the 500 LOC ceiling.
Contains regression tests (previously passing) and per-case target tests.
Uses a raw string so Go escape sequences survive regeneration.
"""

GO_TESTS = r"""package service_test

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"pinned-go-service/internal/handler"
	"pinned-go-service/internal/router"
	"pinned-go-service/internal/store"
)

func newTestRouter() *router.Router {
	st := store.New()
	r := router.New()
	r.Handle("GET", "/health", handler.Health)
	r.Handle("GET", "/items", handler.ListItems)
	r.Handle("POST", "/items", handler.CreateItem)
	r.Handle("GET", "/items/:id", handler.MakeGetItem(st))
	r.Handle("DELETE", "/items/:id", handler.MakeDeleteItem(st))
	return r
}

// --- regression: previously passing checks that must stay green ---

func TestRegressionHealthEndpoint(t *testing.T) {
	req := httptest.NewRequest("GET", "/health", nil)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("health status = %d, want 200", rec.Code)
	}
	var body map[string]string
	if err := json.Unmarshal(rec.Body.Bytes(), &body); err != nil {
		t.Fatal(err)
	}
	if body["status"] != "ok" {
		t.Fatalf("health body = %v", body)
	}
}

func TestRegressionUnknownRoute404(t *testing.T) {
	req := httptest.NewRequest("GET", "/nope", nil)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("unknown route status = %d, want 404", rec.Code)
	}
}

func TestRegressionStoreCRUD(t *testing.T) {
	s := store.New()
	item := s.Add(store.Item{Name: "alpha"})
	if item.ID != 1 {
		t.Fatalf("first ID = %d, want 1", item.ID)
	}
	found, ok := s.Get(1)
	if !ok || found.Name != "alpha" {
		t.Fatalf("Get(1) = %v, %v", found, ok)
	}
	if !s.Delete(1) {
		t.Fatal("Delete(1) = false")
	}
	if _, ok := s.Get(1); ok {
		t.Fatal("Get(1) after delete = found")
	}
}

func TestRegressionRouterPathMatch(t *testing.T) {
	r := router.New()
	r.Handle("GET", "/items/:id", func(w http.ResponseWriter, _ *http.Request) {
		w.WriteHeader(http.StatusOK)
	})
	req := httptest.NewRequest("GET", "/items/42", nil)
	rec := httptest.NewRecorder()
	r.ServeHTTP(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("param route status = %d, want 200", rec.Code)
	}
}

func TestRegressionListItemsEmpty(t *testing.T) {
	req := httptest.NewRequest("GET", "/items", nil)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("list status = %d, want 200", rec.Code)
	}
}

// --- target_validate_create: CreateItem must reject empty names with 422 ---

func TestTargetValidateCreateRejectsEmptyName(t *testing.T) {
	body := bytes.NewBufferString(`{"name":""}`)
	req := httptest.NewRequest("POST", "/items", body)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusUnprocessableEntity {
		t.Fatalf("empty name status = %d, want 422", rec.Code)
	}
}

func TestTargetValidateCreateRejectsWhitespaceName(t *testing.T) {
	body := bytes.NewBufferString(`{"name":"   "}`)
	req := httptest.NewRequest("POST", "/items", body)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusUnprocessableEntity {
		t.Fatalf("whitespace name status = %d, want 422", rec.Code)
	}
}

func TestTargetValidateCreateAcceptsValidName(t *testing.T) {
	body := bytes.NewBufferString(`{"name":"widget"}`)
	req := httptest.NewRequest("POST", "/items", body)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusCreated {
		t.Fatalf("valid name status = %d, want 201", rec.Code)
	}
}

// --- target_trim_name: CreateItem must trim surrounding whitespace ---

func TestTargetTrimNameNormalizesInput(t *testing.T) {
	body := bytes.NewBufferString(`{"name":"  gadget  "}`)
	req := httptest.NewRequest("POST", "/items", body)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusCreated {
		t.Fatalf("trim status = %d, want 201", rec.Code)
	}
	var item store.Item
	if err := json.Unmarshal(rec.Body.Bytes(), &item); err != nil {
		t.Fatal(err)
	}
	if item.Name != "gadget" {
		t.Fatalf("trimmed name = %q, want %q", item.Name, "gadget")
	}
}

// --- target_get_item: GET /items/:id must return one item or 404 ---

func TestTargetGetItemReturnsSingleItem(t *testing.T) {
	st := store.New()
	st.Add(store.Item{Name: "one"})
	st.Add(store.Item{Name: "two"})
	h := handler.MakeGetItem(st)
	r := router.New()
	r.Handle("GET", "/items/:id", h)
	req := httptest.NewRequest("GET", "/items/2", nil)
	rec := httptest.NewRecorder()
	r.ServeHTTP(rec, req)
	if rec.Code != http.StatusOK {
		t.Fatalf("get item status = %d, want 200", rec.Code)
	}
	var item store.Item
	if err := json.Unmarshal(rec.Body.Bytes(), &item); err != nil {
		t.Fatal(err)
	}
	if item.Name != "two" {
		t.Fatalf("got item %q, want %q", item.Name, "two")
	}
}

func TestTargetGetItemMissingReturns404(t *testing.T) {
	st := store.New()
	h := handler.MakeGetItem(st)
	r := router.New()
	r.Handle("GET", "/items/:id", h)
	req := httptest.NewRequest("GET", "/items/99", nil)
	rec := httptest.NewRecorder()
	r.ServeHTTP(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Fatalf("missing item status = %d, want 404", rec.Code)
	}
}

// --- target_delete_item: DELETE /items/:id must remove items ---

func TestTargetDeleteItemRemovesEntry(t *testing.T) {
	st := store.New()
	st.Add(store.Item{Name: "ephemeral"})
	h := handler.MakeDeleteItem(st)
	r := router.New()
	r.Handle("DELETE", "/items/:id", h)
	req := httptest.NewRequest("DELETE", "/items/1", nil)
	rec := httptest.NewRecorder()
	r.ServeHTTP(rec, req)
	if rec.Code != http.StatusNoContent {
		t.Fatalf("delete status = %d, want 204", rec.Code)
	}
	if _, ok := st.Get(1); ok {
		t.Fatal("item still present after delete")
	}
}

// --- target_content_type: error responses must carry JSON content type ---

func TestTargetContentTypeErrorIsJSON(t *testing.T) {
	req := httptest.NewRequest("POST", "/items", strings.NewReader("not json"))
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusBadRequest {
		t.Fatalf("bad json status = %d, want 400", rec.Code)
	}
	ct := rec.Header().Get("Content-Type")
	if ct != "application/json" {
		t.Fatalf("error content-type = %q, want application/json", ct)
	}
}

// --- target_method_mismatch: wrong method on a known path returns 405 ---

func TestTargetMethodMismatchReturns405(t *testing.T) {
	req := httptest.NewRequest("DELETE", "/health", nil)
	rec := httptest.NewRecorder()
	newTestRouter().ServeHTTP(rec, req)
	if rec.Code != http.StatusMethodNotAllowed {
		t.Fatalf("method mismatch status = %d, want 405", rec.Code)
	}
}
"""
