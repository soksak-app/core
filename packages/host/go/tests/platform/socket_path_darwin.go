package platform

// SocketPathLimit answers the length limit in bytes of a unix socket path: sockaddr_un.sun_path has 104 bytes on macOS, and the
// last of them is the terminating NUL.
func SocketPathLimit() (int, error) {
	return 103, nil
}
