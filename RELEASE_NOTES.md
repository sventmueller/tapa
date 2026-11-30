## Fixes

Control-C, Control-Z and Control-\ reach the program running in the terminal again, and job control works as before: in 1.0.13 the shell started without its terminal as the controlling one, so these keys interrupted nothing.
