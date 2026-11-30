#include <stdlib.h>
#include <string.h>

#include "ErosionBridge.h"
#include "dev_erosion_host_ErosionBridge.h"

JNIEXPORT jbyteArray JNICALL Java_dev_erosion_host_ErosionBridge_exchange(
    JNIEnv *env, jclass type, jbyteArray data) {
  (void)type;
  jsize len = (*env)->GetArrayLength(env, data);
  char *request = malloc((size_t)len + 1);
  if (!request) return NULL;
  (*env)->GetByteArrayRegion(env, data, 0, len, (jbyte *)request);
  request[len] = 0;
  char *response = erosion_exchange(request);
  free(request);
  jsize size = (jsize)strlen(response);
  jbyteArray result = (*env)->NewByteArray(env, size);
  if (result)
    (*env)->SetByteArrayRegion(env, result, 0, size, (const jbyte *)response);
  erosion_release(response);
  return result;
}

// Cache the class on the loading thread, where the application's class loader is active.
static JavaVM *vm;
static jclass bridge_class;
static jmethodID post_wake;

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *java_vm, void *reserved) {
  (void)reserved;
  JNIEnv *env;
  if ((*java_vm)->GetEnv(java_vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  jclass local = (*env)->FindClass(env, "dev/erosion/host/ErosionBridge");
  if (!local) return JNI_ERR;
  bridge_class = (*env)->NewGlobalRef(env, local);
  (*env)->DeleteLocalRef(env, local);
  if (!bridge_class) return JNI_ERR;
  post_wake = (*env)->GetStaticMethodID(env, bridge_class, "postWake", "(J)V");
  if (!post_wake) return JNI_ERR;
  vm = java_vm;
  return JNI_VERSION_1_6;
}

static void wake_host(uint64_t attachment) {
  JNIEnv *env;
  jint state = (*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6);
  if (state == JNI_EDETACHED) {
    if ((*vm)->AttachCurrentThread(vm, &env, NULL) != JNI_OK) return;
  } else if (state != JNI_OK) return;
  (*env)->CallStaticVoidMethod(env, bridge_class, post_wake, (jlong)attachment);
  if (state == JNI_EDETACHED) (*vm)->DetachCurrentThread(vm);
}

JNIEXPORT jlong JNICALL Java_dev_erosion_host_ErosionBridge_attach(JNIEnv *env, jclass type) {
  (void)env; (void)type;
  return (jlong)erosion_attach(wake_host);
}

JNIEXPORT void JNICALL Java_dev_erosion_host_ErosionBridge_detach(JNIEnv *env, jclass type, jlong id) {
  (void)env; (void)type;
  erosion_detach((uint64_t)id);
}
