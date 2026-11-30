#pragma once
char *erosion_exchange(const char *value);
void erosion_release(char *value);

#include <stdint.h>
uint64_t erosion_attach(void (*wake)(uint64_t));
void erosion_detach(uint64_t attachment);
