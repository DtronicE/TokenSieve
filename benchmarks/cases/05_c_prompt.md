Write a C program for an STM32F103 at 72 MHz. It must not use dynamic allocation. The UART must run at exactly 115200 baud. The ISR should take at most 5 microseconds.

```c
void USART1_IRQHandler(void) {
    if (USART1->SR & USART_SR_RXNE) {
        rx_buf[rx_head++ & 0x3F] = USART1->DR;
    }
}
```

Please note that it is very important that the buffer size stays 64 bytes. Please note that it is very important that the buffer size stays 64 bytes.
