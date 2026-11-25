<script setup lang="ts">
/**
 * 提示条堆叠：右下角自下而上追加，默认 5.2 秒、常驻 9 秒由 Mock 自动移除。
 *
 * 图标按语义色分成功 / 提醒 / 护眼三种，右侧叉立即关掉这一条。
 * 带动作按钮的提示条（如内容库的「模拟导入一条视频」）点按钮先执行动作命令，
 * 命令成功才收起这一条；失败时保留提示条，失败说明由命令侧给出。
 */
import { computed } from 'vue';

import type { IconName, ToastItem, ToastKind } from '../../api/types';
import { useToastStore } from '../../stores/useToastStore';
import AppIcon from '../../components/AppIcon.vue';

/** 提示条上的可选动作：04 的提示条挂真实命令，其余提示条只有关闭。 */
interface ToastActionFields {
  /** 动作命令 id，缺省表示只关闭这一条。 */
  actionAct?: string | null;
  /** 动作命令入参。 */
  actionArgs?: Record<string, unknown>;
}

const store = useToastStore();

/** 当前提示条列表。 */
const toasts = computed<ToastItem[]>(() => store.state);

/** 语义色对应的图标。 */
const ICON_OF: Record<ToastKind, IconName> = { ok: 'check', warn: 'bell', eye: 'eye' };

/** 读出提示条上的动作字段；字段由 04 的提示条按需携带。 */
function actionOf(toast: ToastItem): ToastActionFields {
  return toast as ToastItem & ToastActionFields;
}

/** 动作按钮的 `data-act`：没有动作时就是关闭。 */
function actionActOf(toast: ToastItem): string {
  return actionOf(toast).actionAct ?? 'toast-dismiss';
}

/** 立即关掉一条提示条。 */
function dismiss(id: string): void {
  void store.dispatch('toast-dismiss', { id });
}

/** 点动作按钮：有动作时只执行命令、保留提示条；没有动作时就是关闭。 */
async function runAction(toast: ToastItem): Promise<void> {
  const action = actionOf(toast);
  if (!action.actionAct) {
    dismiss(toast.id);
    return;
  }
  await store.dispatch<unknown>(action.actionAct, action.actionArgs);
}
</script>

<template>
  <div class="toast-stack" id="toast-stack">
    <div v-for="toast in toasts" :key="toast.id" class="toast" role="status">
      <span class="toast-ic" :data-kind="toast.kind" aria-hidden="true">
        <AppIcon :name="ICON_OF[toast.kind]" :size="14" />
      </span>
      <div>
        <strong>{{ toast.title }}</strong>
        <p v-if="toast.body">{{ toast.body }}</p>
        <div v-if="toast.actionLabel" class="toast-act">
          <button type="button" class="btn btn-ghost btn-sm" :data-act="actionActOf(toast)" @click="runAction(toast)">
            {{ toast.actionLabel }}
          </button>
        </div>
      </div>
      <button type="button" class="icon-btn" data-act="toast-dismiss" aria-label="关闭提示" @click="dismiss(toast.id)">
        <AppIcon name="close" :size="12" />
      </button>
    </div>
  </div>
</template>
