#include "slint.h"
#include "ui.h"
#include "pico/stdlib.h"

int main() {
    stdio_init_all();
    
    auto ui = MainWindow::create();
    ui->run();
    
    return 0;
}