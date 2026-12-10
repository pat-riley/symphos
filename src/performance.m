#include <mach/mach.h>
#include <stdint.h>
int32_t symphos_memory(uint64_t *resident, uint64_t *footprint) {
    task_vm_info_data_t info = {0};
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    kern_return_t result = task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count);
    if (result == KERN_SUCCESS) { *resident = info.resident_size; *footprint = info.phys_footprint; }
    return (int32_t)result;
}
