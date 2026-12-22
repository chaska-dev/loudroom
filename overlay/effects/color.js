/** Shows people in gray until they speak. Without it they always keep their color. */
export default {
  stylesheet: 'color.css',

  update(element, person) {
    element.classList.toggle('reacts-color', person.color);
  },
};
