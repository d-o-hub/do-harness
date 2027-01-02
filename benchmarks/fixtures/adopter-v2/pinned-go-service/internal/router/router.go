// Package router provides a minimal method+path HTTP router.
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
