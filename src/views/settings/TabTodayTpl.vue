<script setup lang="ts">
/**
 * 今日任务模板页签：左侧模板列表 + 右侧编辑区 + 底部两个新建入口。
 *
 * 视图数据全部来自 `TemplatesView`；页签只做选择、确认删除与转发新建命令。
 * 编辑区的条目操作在 `TemplateEditor` 里，与今日任务共用同一套卡片组件。
 */
import { computed } from 'vue';

import type { TemplatesView } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';
import { confirm } from '../../composables/useConfirm';
import { useTemplatesStore } from '../../stores/useTemplatesStore';
import TemplateEditor from './TemplateEditor.vue';
import TemplateList from './TemplateList.vue';

const store = useTemplatesStore();

/** 模板视图；尚未加载时为 `null`。 */
const view = computed<TemplatesView | null>(() => store.state);
/** 全部模板。 */
const templates = computed(() => view.value?.templates ?? []);
/** 当前选中的模板 id。 */
const selectedId = computed(() => view.value?.selectedId ?? '');
/** 当前模板；没有模板时为 `null`。 */
const current = computed(
  () => templates.value.find((template) => template.id === selectedId.value) ?? null,
);

/**
 * 执行一个模板命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 */
function run(name: string, args: Record<string, unknown> = {}): void {
  void store.dispatch(name, args);
}

/**
 * 选中一个模板。
 *
 * @param id 模板 id
 */
function select(id: string): void {
  run('tpl-select', { id });
}

/** 新增「新模板」并选中。 */
function addTemplate(): void {
  run('tpl-add');
}

/** 用今日清单生成模板；今天没有任务时 Mock 只给提示。 */
function captureTemplate(): void {
  run('tpl-capture');
}

/**
 * 删除模板：先确认，删后自动选中剩下的第一条。
 *
 * @param id 模板 id
 */
async function removeTemplate(id: string): Promise<void> {
  const template = templates.value.find((item) => item.id === id);
  if (!template) return;
  const ok = await confirm({
    title: '删除模板',
    body: `“${template.name}” 删除后不再出现在套用列表里。`,
    okLabel: '删除',
    danger: true,
  });
  if (!ok) return;
  run('tpl-del', { id });
}
</script>

<template>
  <section class="panel tpl-panel">
    <h2 class="panel-title">今日任务模板</h2>
    <p class="hint tpl-hint">
      把常用的一天存成模板，用来留档或改一版再抄。模板和今日任务用的是同一套清单组件，可直接改内容、调层级，也可以切到 Markdown 编写。
    </p>

    <div v-if="current" class="rem">
      <TemplateList :templates="templates" :selected-id="selectedId" @select="select" />
      <TemplateEditor
        :template="current"
        :markdown-mode="view?.markdownMode ?? false"
        :markdown-text="view?.markdownText ?? ''"
        @delete="removeTemplate"
      />
    </div>
    <p v-else class="hint tpl-empty">还没有模板，先新增一个。</p>

    <div class="panel-foot">
      <button type="button" class="btn btn-ghost btn-sm" data-act="tpl-add" @click="addTemplate">
        <AppIcon name="plus" :size="13" />
        新增模板
      </button>
      <button type="button" class="btn btn-ghost btn-sm" data-act="tpl-capture" @click="captureTemplate">
        <AppIcon name="list" :size="13" />
        用今天清单生成模板
      </button>
    </div>
  </section>
</template>

<style src="../../styles/modules/05-templates.css"></style>
