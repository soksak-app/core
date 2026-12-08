//go:build darwin

package darwin

import "os"

// Folders reads path with os.ReadDir, whose descriptor of the folder keeps no process from removing the folder or its entries.
func (implementation) Folders(path string) ([]string, error) {
	entries, err := os.ReadDir(path)
	if err != nil {
		return nil, err
	}
	var names []string
	for _, entry := range entries {
		if entry.IsDir() {
			names = append(names, entry.Name())
		}
	}
	return names, nil
}
