package main

import (
	"encoding/json"
	"errors"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"time"
)

const defaultPort = "8080"

type Post struct {
	UserID int    `json:"userId"`
	ID     int    `json:"id"`
	Title  string `json:"title"`
	Body   string `json:"body"`
}

type ErrorResponse struct {
	Error string `json:"error"`
}

// resolveDataPath resolves the shared JSON file path whether run from hybrid-assignment/ or go-serve/.
func resolveDataPath() string {
	if custom := strings.TrimSpace(os.Getenv("DATA_FILE")); custom != "" {
		return custom
	}

	if cwd, err := os.Getwd(); err == nil && filepath.Base(cwd) == "go-serve" {
		return filepath.Join("..", "data", "posts.json")
	}

	return filepath.Join("data", "posts.json")
}

func writeJSON(w http.ResponseWriter, status int, payload any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(payload); err != nil {
		log.Printf("error encoding JSON response: %v", err)
	}
}

func serveHandler(dataPath string) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet {
			writeJSON(w, http.StatusMethodNotAllowed, ErrorResponse{
				Error: "Method not allowed. Use GET /serve.",
			})
			return
		}

		raw, err := os.ReadFile(dataPath)
		if err != nil {
			if errors.Is(err, os.ErrNotExist) {
				writeJSON(w, http.StatusNotFound, ErrorResponse{
					Error: "Data file not found. Please call the Rust /fetch API first.",
				})
				return
			}

			log.Printf("error reading data file %q: %v", dataPath, err)
			writeJSON(w, http.StatusInternalServerError, ErrorResponse{
				Error: "Failed to read data file.",
			})
			return
		}

		var posts []Post
		if err := json.Unmarshal(raw, &posts); err != nil {
			log.Printf("error parsing JSON from %q: %v", dataPath, err)
			writeJSON(w, http.StatusInternalServerError, ErrorResponse{
				Error: "Failed to parse JSON data file.",
			})
			return
		}

		writeJSON(w, http.StatusOK, posts)
	}
}

func main() {
	dataPath := resolveDataPath()

	mux := http.NewServeMux()
	mux.HandleFunc("/serve", serveHandler(dataPath))

	port := strings.TrimSpace(os.Getenv("PORT"))
	if port == "" {
		port = defaultPort
	}
	listenAddr := ":" + port

	server := &http.Server{
		Addr:              listenAddr,
		Handler:           mux,
		ReadHeaderTimeout: 5 * time.Second,
	}

	log.Printf("go-serve listening on http://localhost%s (reading from %s)", listenAddr, dataPath)
	if err := server.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		log.Fatalf("go-serve server error: %v", err)
	}
}
