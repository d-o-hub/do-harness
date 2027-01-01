// Command pinned-go-service runs a small dependency-free HTTP service.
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
