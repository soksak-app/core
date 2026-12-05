//go:build linux

package linux

import (
	"fmt"
	"os"
	"syscall"
)

func (implementation) ReplaceStandardError(file *os.File) error {
	// Dup3 with no flags is dup2 for two different descriptors; linux/arm64 and linux/riscv64 have no dup2 system call.
	if err := syscall.Dup3(int(file.Fd()), int(os.Stderr.Fd()), 0); err != nil {
		return fmt.Errorf("replace standard error: %w", err)
	}
	return nil
}
