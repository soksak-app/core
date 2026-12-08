//! The checks of the socket folder of the local endpoint on macOS (tests/support/endpoint_socket.rs).
#![cfg(target_os = "macos")]

use soksak_host_test_support::platform::endpoint_socket;

// contract: endpoint.socket.private-modes
#[test]
fn the_socket_folder_and_the_socket_are_private_to_the_user() {
    endpoint_socket::the_socket_folder_and_the_socket_are_private_to_the_user();
}

// contract: endpoint.socket.sweeps-ended-process-sockets
#[test]
fn sockets_of_ended_processes_are_removed() {
    endpoint_socket::sockets_of_ended_processes_are_removed();
}

// contract: endpoint.socket.refuses-open-directory
#[test]
fn a_socket_directory_open_to_others_is_refused() {
    endpoint_socket::a_socket_directory_open_to_others_is_refused();
}

// contract: endpoint.socket.refuses-foreign-owner
#[test]
fn a_socket_directory_of_another_user_is_refused() {
    endpoint_socket::a_socket_directory_of_another_user_is_refused();
}

// contract: endpoint.socket.refuses-non-directory
#[test]
fn a_socket_path_that_is_not_a_directory_is_refused() {
    endpoint_socket::a_socket_path_that_is_not_a_directory_is_refused();
}

// contract: endpoint.socket.path-over-limit
#[test]
fn a_socket_path_over_the_limit_is_refused() {
    endpoint_socket::a_socket_path_over_the_limit_is_refused();
}
